//! Opt-in GPU texture preparation, first integration: isolated synchronous
//! compute queue, existing CPU staging stays authoritative on any failure.
//! Narrow non-XOR, single-subresource 32-bit layout; no title-specific data.
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{Interface, Result, s};
use victory_formats::texture::{Dimension, Layout, Swizzle};

const MIB: u64 = 1 << 20;
const CAP: u64 = 8 * MIB; // each device-local buffer
const MARGIN: u64 = 512 * MIB;
const MIN_BYTES: usize = 256 << 10;

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=3,b0),SRV(t0),UAV(u0)"
ByteAddressBuffer src : register(t0);
RWByteAddressBuffer dst : register(u0);
cbuffer Params : register(b0) { uint width; uint height; uint axes; };
[RootSignature(RS)]
[numthreads(16,16,1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    uint x = src.Load(axes + id.x * 4);
    uint y = src.Load(axes + (width + id.y) * 4);
    dst.Store((id.y * width + id.x) * 4, src.Load(x + y));
}
"#;

#[derive(Debug)]
struct Plan {
    w: u32,
    h: u32,
    axes_at: u32,
    offsets: Vec<u32>,
    input_bytes: u64,
    output_bytes: u64,
    pitch: usize,
}

impl Plan {
    fn make(layout: &Layout, input: usize, output: usize, pitch: usize, min: usize) -> Option<Self> {
        let d = layout.desc;
        if d.dimension != Dimension::Tex2d || d.depth != 1 || d.mips != 1
            || d.samples != 1 || d.element_bytes != 4 || d.block != 1
            || layout.thick || layout.slices != 1 || layout.first_tail_mip == 0
            || d.swizzle == Swizzle::LINEAR || d.swizzle.xor() || !layout.addressable()
            || input < min || input as u64 != layout.size || !input.is_multiple_of(4)
        { return None; }
        let m = layout.mips.first()?;
        if m.depth != 1 || m.width == 0 || m.height == 0 || m.tail.is_some() { return None; }
        let row = (m.width as usize).checked_mul(4)?;
        let bytes = row.checked_mul(m.height as usize)?;
        let needed = (m.height as usize - 1).checked_mul(pitch)?.checked_add(row)?;
        let count = (m.width as usize).checked_add(m.height as usize)?;
        let input_bytes = input.checked_add(count.checked_mul(4)?)?;
        if pitch < row || output < needed || bytes as u64 > CAP || input_bytes as u64 > CAP {
            return None;
        }
        // Non-XOR 2D layouts in Layout::offset are base + row + column.
        // Offset(0,y) includes the base; subtract it from the x axis only.
        let origin = layout.offset(0, 0, 0, 0).ok()?;
        let mut offsets = Vec::with_capacity(count);
        for x in 0..m.width {
            let n = layout.offset(0, x, 0, 0).ok()?.checked_sub(origin)?;
            offsets.push(u32::try_from(n).ok()?);
        }
        for y in 0..m.height {
            offsets.push(u32::try_from(layout.offset(0, 0, y, 0).ok()?).ok()?);
        }
        if offsets.iter().any(|x| !x.is_multiple_of(4)) { return None; }
        let max_x = *offsets[..m.width as usize].iter().max()? as u64;
        let max_y = *offsets[m.width as usize..].iter().max()? as u64;
        if max_x + max_y + 4 > input as u64 { return None; }
        Some(Self { w: m.width, h: m.height, axes_at: input as u32, offsets,
            input_bytes: input_bytes as u64, output_bytes: bytes as u64, pitch })
    }
}

struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: owned event, no outstanding GPU wait on normal destruction.
        unsafe { let _ = CloseHandle(self.0); }
    }
}

struct Pool {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    command: ID3D12CommandList,
    fence: ID3D12Fence,
    event: Event,
    serial: u64,
    pending: bool,
    root: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    upload: ID3D12Resource,
    source: ID3D12Resource,
    dest: ID3D12Resource,
    readback: ID3D12Resource,
}
// SAFETY: all COM resources are free-threaded. Access to the pool/event
// is serialized by the mutex, and a submitted list is never reused early.
unsafe impl Send for Pool {}

impl Pool {
    fn new(device: &ID3D12Device) -> Result<Self> {
        let shader = crate::host::compile_now(SOURCE, s!("main"), s!("cs_5_1"))?;
        // SAFETY: own shader, resources and out pointers; no work submitted.
        unsafe {
            let root: ID3D12RootSignature = device.CreateRootSignature(0, &shader)?;
            let pipeline = device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: shader.as_ptr().cast(), BytecodeLength: shader.len() },
                ..Default::default()
            })?;
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default()
            })?;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            list.Close()?;
            let command = list.cast()?;
            let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let event = Event(CreateEventW(None, false, false, None)?);
            let buffer = |kind, flags, state| -> Result<ID3D12Resource> {
                let mut out: Option<ID3D12Resource> = None;
                device.CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES { Type: kind, CreationNodeMask: 1, VisibleNodeMask: 1, ..Default::default() },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: CAP, Height: 1, DepthOrArraySize: 1, MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, Flags: flags, ..Default::default()
                    }, state, None, &mut out)?;
                out.ok_or_else(windows::core::Error::empty)
            };
            Ok(Self {
                device: device.clone(), queue, allocator, list, command, fence, event, serial: 0, pending: false, root, pipeline,
                upload: buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ)?,
                source: buffer(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COMMON)?,
                dest: buffer(D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON)?,
                readback: buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST)?,
            })
        }
    }

    fn run(&mut self, plan: &Plan, tiled: &[u8], output: &mut [u8]) -> Result<()> {
        use crate::host::transition;
        // SAFETY: Plan bounds all copies and all shader offsets. The only GPU
        // resources referenced are owned by this pool. No title resources or
        // memory are referenced by its command list. CPU output is untouched
        // until successful completion; row padding is left intact.
        unsafe {
            let mut ptr = std::ptr::null_mut();
            self.upload.Map(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }), Some(&mut ptr))?;
            let p = ptr.cast::<u8>();
            std::ptr::copy_nonoverlapping(tiled.as_ptr(), p, tiled.len());
            std::ptr::copy_nonoverlapping(plan.offsets.as_ptr().cast::<u8>(), p.add(plan.axes_at as usize), plan.offsets.len() * 4);
            self.upload.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: plan.input_bytes as usize }));
            self.allocator.Reset()?;
            self.list.Reset(&self.allocator, None)?;
            self.list.ResourceBarrier(&[
                transition(&self.source, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST),
                transition(&self.dest, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS),
            ]);
            self.list.CopyBufferRegion(&self.source, 0, &self.upload, 0, plan.input_bytes);
            self.list.ResourceBarrier(&[transition(&self.source, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
            self.list.SetComputeRootSignature(&self.root);
            self.list.SetPipelineState(&self.pipeline);
            let args = [plan.w, plan.h, plan.axes_at];
            self.list.SetComputeRoot32BitConstants(0, 3, args.as_ptr().cast(), 0);
            self.list.SetComputeRootShaderResourceView(1, self.source.GetGPUVirtualAddress());
            self.list.SetComputeRootUnorderedAccessView(2, self.dest.GetGPUVirtualAddress());
            self.list.Dispatch(plan.w.div_ceil(16), plan.h.div_ceil(16), 1);
            self.list.ResourceBarrier(&[
                transition(&self.source, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COMMON),
                transition(&self.dest, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE),
            ]);
            self.list.CopyBufferRegion(&self.readback, 0, &self.dest, 0, plan.output_bytes);
            self.list.ResourceBarrier(&[transition(&self.dest, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON)]);
            self.list.Close()?;
            self.serial = self.serial.checked_add(1).ok_or_else(windows::core::Error::empty)?;
            self.pending = true;
            self.queue.ExecuteCommandLists(&[Some(self.command.clone())]);
            self.queue.Signal(&self.fence, self.serial)?;
            self.fence.SetEventOnCompletion(self.serial, self.event.0)?;
            if WaitForSingleObject(self.event.0, 2000) != WAIT_OBJECT_0
                || self.fence.GetCompletedValue() < self.serial {
                return Err(windows::core::Error::empty());
            }
            self.device.GetDeviceRemovedReason()?;
            self.pending = false;
            let mut ptr = std::ptr::null_mut();
            self.readback.Map(0, Some(&D3D12_RANGE { Begin: 0, End: plan.output_bytes as usize }), Some(&mut ptr))?;
            let row = plan.w as usize * 4;
            for y in 0..plan.h as usize {
                std::ptr::copy_nonoverlapping(ptr.cast::<u8>().add(y * row), output.as_mut_ptr().add(y * plan.pitch), row);
            }
            self.readback.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
            Ok(())
        }
    }
}

static POOL: Mutex<Option<Pool>> = Mutex::new(None);
static FAILED: AtomicBool = AtomicBool::new(false);
static OK: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_GPU_PREPARE").is_some_and(|v| v == "1");
        if on { tracing::info!("GPU preparation experiment enabled: bounded synchronous detile, CPU fallback"); }
        on
    })
}

pub(crate) fn try_detile(layout: &Layout, tiled: &[u8], output: &mut [u8], pitch: usize) -> bool {
    if !enabled() || FAILED.load(Relaxed) { return false; }
    let start = std::time::Instant::now();
    let Some(plan) = Plan::make(layout, tiled.len(), output.len(), pitch, MIN_BYTES) else { return false };
    let Some(host) = crate::host::host_made() else { return false };
    if host.software { return false; }
    // No worker waits for another worker's GPU preparation. CPU fallback
    // is cheaper than building a new contention point.
    let Ok(mut slot) = POOL.try_lock() else { return false };
    if FAILED.load(Relaxed) { return false; }
    let Some([budget, used, _, _]) = host.video_memory() else { return false };
    let need = MARGIN + if slot.is_none() { CAP * 2 } else { 0 };
    if budget.saturating_sub(used) < need {
        // Last run completed, no outstanding GPU work in a reusable pool.
        *slot = None;
        return false;
    }
    if slot.is_none() {
        match Pool::new(&host.device) {
            Ok(p) => *slot = Some(p),
            Err(e) => {
                FAILED.store(true, Relaxed);
                tracing::warn!(error = %e, "GPU preparation initialization failed; CPU fallback for this run");
                return false;
            }
        }
    }
    let Some(pool) = slot.as_mut() else { return false };
    if let Err(e) = pool.run(&plan, tiled, output) {
        FAILED.store(true, Relaxed);
        // After an uncertain submission, keep its resources alive until
        // process exit. Never release or reuse an in-flight command list.
        if let Some(p) = slot.take() && p.pending { std::mem::forget(p); }
        tracing::warn!(error = %e, "GPU preparation failed; disabled for this run, CPU fallback");
        return false;
    }
    let n = OK.fetch_add(1, Relaxed) + 1;
    US.fetch_add(start.elapsed().as_micros() as u64, Relaxed);
    BYTES.fetch_add(plan.output_bytes, Relaxed);
    if n == 1 || n.is_multiple_of(100) {
        tracing::info!(count = n, bytes = BYTES.load(Relaxed), total_us = US.load(Relaxed),
            "GPU preparation completed (includes mapping, transfer, wait and readback)");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use victory_formats::texture::Desc;

    fn layout(w: u32, h: u32, swizzle: Swizzle) -> Layout {
        Layout::new(&Desc { dimension: Dimension::Tex2d, width: w, height: h, depth: 1,
            mips: 1, element_bytes: 4, block: 1, samples: 1, swizzle }).unwrap()
    }
    #[test]
    fn gpu_preparation_plan_matches_layout_offsets() {
        for sw in [Swizzle::SW_256B_S, Swizzle::SW_4KB_S, Swizzle::SW_64KB_D] {
            let l = layout(259, 133, sw);
            let pitch = 259 * 4 + 12;
            let p = Plan::make(&l, l.size as usize, pitch * 133, pitch, 0).unwrap();
            for y in 0..p.h {
                for x in 0..p.w {
                    assert_eq!(u64::from(p.offsets[x as usize]) + u64::from(p.offsets[(p.w+y) as usize]),
                        l.offset(0,x,y,0).unwrap());
                }
            }
            assert!(Plan::make(&l, l.size as usize - 1, pitch * 133, pitch, 0).is_none());
            assert!(Plan::make(&l, l.size as usize, 1, pitch, 0).is_none());
            assert!(Plan::make(&l, l.size as usize, pitch * 133, 1, 0).is_none());
        }
        let l = layout(259,133,Swizzle::LINEAR);
        assert!(Plan::make(&l,l.size as usize,259*133*4,259*4,0).is_none());
    }

    #[test]
    fn gpu_preparation_warp_matches_cpu_detile() {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        let adapter = crate::host::warp_adapter().expect("WARP adapter");
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: own device, no existing host state.
        unsafe { D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap(); }
        let mut pool = Pool::new(&device.unwrap()).unwrap();
        for sw in [Swizzle::SW_256B_S, Swizzle::SW_4KB_S, Swizzle::SW_64KB_D] {
            let l = layout(259,133,sw);
            let pitch = 259*4+12;
            let mut cpu = vec![0xa5; pitch*133];
            let mut gpu = cpu.clone();
            let p = Plan::make(&l,l.size as usize,gpu.len(),pitch,0).unwrap();
            for seed in [1usize, 37] {
                let src: Vec<u8> = (0..l.size as usize).map(|i| ((i ^ (i >> 9)).wrapping_mul(seed)) as u8).collect();
                l.detile(&src,0,0,&mut cpu,pitch,pitch*133).unwrap();
                let result = pool.run(&p,&src,&mut gpu);
                if result.is_err() && pool.pending { std::mem::forget(pool); panic!("GPU completion failed"); }
                result.unwrap();
                assert_eq!(cpu,gpu,"{sw:?}, seed {seed}");
            }
        }
    }
}
