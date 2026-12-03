// Standalone D3D12 synthetic tile conversion benchmark. No engine or title inputs.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d12.h>
#include <d3d12sdklayers.h>
#include <dxgi1_4.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>
using Microsoft::WRL::ComPtr;
using Clock = std::chrono::steady_clock;
constexpr uint64_t MiB = 1024ull * 1024;
constexpr uint64_t reserve = 512 * MiB;
constexpr uint64_t cap = 256 * MiB;
constexpr uint64_t room(uint64_t budget, uint64_t usage) {
    return budget > usage && budget - usage > reserve
        ? std::min(cap, budget - usage - reserve) : 0;
}
static_assert(room(1024*MiB, 256*MiB) == 256*MiB);
static_assert(room(1024*MiB, 900*MiB) == 0);
static_assert(room(1024*MiB, 1100*MiB) == 0);
static_assert(room(1024*MiB, 448*MiB) == 64*MiB);
static_assert(room(1024*MiB, 512*MiB) == 0);
static_assert(room(0, 0) == 0);

void check(HRESULT hr, const char* op) {
    if (FAILED(hr)) {
        std::cerr << op << " HRESULT=0x" << std::hex << static_cast<uint32_t>(hr) << std::dec << '\n';
        throw std::runtime_error(op);
    }
}
#define HR(expr) check((expr), #expr)
double elapsed(Clock::time_point start) {
    return std::chrono::duration<double, std::milli>(Clock::now() - start).count();
}
uint32_t pattern(uint32_t i, uint32_t seed) {
    uint32_t x = i ^ seed;
    x ^= x >> 16; x *= 0x7feb352du;
    x ^= x >> 15; x *= 0x846ca68bu;
    return x ^ (x >> 16);
}
size_t tiled_index(uint32_t x, uint32_t y, uint32_t w) {
    return (size_t(y / 8) * (w / 8) + x / 8) * 64 + (y % 8) * 8 + x % 8;
}
const char* shader = R"(
ByteAddressBuffer source : register(t0);
RWByteAddressBuffer result : register(u0);
cbuffer Dimensions : register(b0) { uint width; uint height; };
[numthreads(16,16,1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    uint offset = ((id.y / 8) * (width / 8) + id.x / 8) * 64
                  + (id.y % 8) * 8 + id.x % 8;
    result.Store((id.y * width + id.x) * 4, source.Load(offset * 4));
}
)";
struct Event {
    HANDLE h = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    Event() { if (!h) throw std::runtime_error("CreateEvent"); }
    ~Event() { CloseHandle(h); }
    Event(const Event&) = delete;
    Event& operator=(const Event&) = delete;
};
struct Context {
    ComPtr<IDXGIAdapter1> adapter;
    ComPtr<IDXGIAdapter3> budget_adapter;
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList> list;
    ComPtr<ID3D12Fence> fence;
    ComPtr<ID3D12RootSignature> root;
    ComPtr<ID3D12PipelineState> pipeline;
    Event event;
    uint64_t serial = 0;
    bool warp;
    explicit Context(bool software, bool debug) : warp(software) {
        if (debug) {
            ComPtr<ID3D12Debug> layer;
            HR(D3D12GetDebugInterface(IID_PPV_ARGS(&layer)));
            layer->EnableDebugLayer();
        }
        ComPtr<IDXGIFactory4> factory;
        HR(CreateDXGIFactory1(IID_PPV_ARGS(&factory)));
        if (warp) {
            HR(factory->EnumWarpAdapter(IID_PPV_ARGS(&adapter)));
            HR(D3D12CreateDevice(adapter.Get(), D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&device)));
        } else {
            for (UINT i=0;;++i) {
                ComPtr<IDXGIAdapter1> candidate;
                HRESULT hr = factory->EnumAdapters1(i, &candidate);
                if (hr == DXGI_ERROR_NOT_FOUND) break;
                HR(hr);
                DXGI_ADAPTER_DESC1 desc{};
                HR(candidate->GetDesc1(&desc));
                if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) continue;
                ComPtr<ID3D12Device> test;
                if (SUCCEEDED(D3D12CreateDevice(candidate.Get(), D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&test)))) {
                    adapter = candidate; device = test; break;
                }
            }
            if (!device) throw std::runtime_error("No hardware D3D12 adapter; use --warp only for correctness");
            HR(adapter.As(&budget_adapter));
        }
        DXGI_ADAPTER_DESC1 desc{};
        HR(adapter->GetDesc1(&desc));
        char adapter_name[512]{};
        WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, adapter_name, sizeof(adapter_name), nullptr, nullptr);
        std::cout << "adapter=" << adapter_name << '\n';
        D3D12_COMMAND_QUEUE_DESC q{};
        q.Type = D3D12_COMMAND_LIST_TYPE_DIRECT;
        HR(device->CreateCommandQueue(&q, IID_PPV_ARGS(&queue)));
        HR(device->CreateCommandAllocator(q.Type, IID_PPV_ARGS(&allocator)));
        HR(device->CreateCommandList(0, q.Type, allocator.Get(), nullptr, IID_PPV_ARGS(&list)));
        HR(list->Close());
        HR(device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(&fence)));
        D3D12_ROOT_PARAMETER params[3]{};
        params[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_SRV;
        params[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_UAV;
        params[2].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[2].Constants.Num32BitValues = 2;
        for (auto& p : params) p.ShaderVisibility = D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC rs{};
        rs.NumParameters = 3; rs.pParameters = params;
        ComPtr<ID3DBlob> serialized, errors, cs;
        HR(D3D12SerializeRootSignature(&rs, D3D_ROOT_SIGNATURE_VERSION_1,
                                       &serialized, &errors));
        HR(device->CreateRootSignature(0, serialized->GetBufferPointer(),
                                        serialized->GetBufferSize(), IID_PPV_ARGS(&root)));
        HRESULT hr = D3DCompile(shader, std::strlen(shader), "synthetic-detile", nullptr, nullptr,
                                "main", "cs_5_1", D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &cs, &errors);
        if (FAILED(hr) && errors) std::cerr << static_cast<const char*>(errors->GetBufferPointer());
        HR(hr);
        D3D12_COMPUTE_PIPELINE_STATE_DESC pso{};
        pso.pRootSignature = root.Get();
        pso.CS = {cs->GetBufferPointer(), cs->GetBufferSize()};
        HR(device->CreateComputePipelineState(&pso, IID_PPV_ARGS(&pipeline)));
    }
    bool has_room(uint64_t needed) {
        if (warp) return true; // software correctness, not a VRAM measurement
        DXGI_QUERY_VIDEO_MEMORY_INFO info{};
        HR(budget_adapter->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &info));
        std::cout << "budget_MiB=" << info.Budget/MiB << " usage_MiB=" << info.CurrentUsage/MiB
                  << " proposed_room_MiB=" << room(info.Budget, info.CurrentUsage)/MiB << '\n';
        return needed <= room(info.Budget, info.CurrentUsage);
    }
    ComPtr<ID3D12Resource> buffer(uint64_t size, D3D12_HEAP_TYPE heap,
                                  D3D12_RESOURCE_STATES state, bool uav = false) {
        D3D12_HEAP_PROPERTIES h{};
        h.Type = heap; h.CreationNodeMask = h.VisibleNodeMask = 1;
        D3D12_RESOURCE_DESC d{};
        d.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
        d.Width = size; d.Height = 1; d.DepthOrArraySize = 1; d.MipLevels = 1;
        d.SampleDesc.Count = 1; d.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
        d.Flags = uav ? D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS : D3D12_RESOURCE_FLAG_NONE;
        ComPtr<ID3D12Resource> r;
        HR(device->CreateCommittedResource(&h, D3D12_HEAP_FLAG_NONE, &d, state,
                                            nullptr, IID_PPV_ARGS(&r)));
        return r;
    }
    void begin() { HR(allocator->Reset()); HR(list->Reset(allocator.Get(), nullptr)); }
    void transition(ID3D12Resource* r, D3D12_RESOURCE_STATES before, D3D12_RESOURCE_STATES after) {
        D3D12_RESOURCE_BARRIER b{};
        b.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        b.Transition = {r, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, before, after};
        list->ResourceBarrier(1, &b);
    }
    void finish() {
        HR(list->Close());
        ID3D12CommandList* lists[] = {list.Get()};
        queue->ExecuteCommandLists(1, lists);
        HR(queue->Signal(fence.Get(), ++serial));
        HR(fence->SetEventOnCompletion(serial, event.h));
        if (WaitForSingleObject(event.h, 60000) != WAIT_OBJECT_0)
            throw std::runtime_error("GPU completion timeout");
        HR(device->GetDeviceRemovedReason());
    }
    void check_debug(bool enabled) {
        if (!enabled) return;
        ComPtr<ID3D12InfoQueue> info;
        HR(device.As(&info));
        for (UINT64 i = 0; i < info->GetNumStoredMessages(); ++i) {
            SIZE_T len=0;
            HR(info->GetMessage(i, nullptr, &len));
            std::vector<unsigned char> buf(len);
            auto* msg=reinterpret_cast<D3D12_MESSAGE*>(buf.data());
            HR(info->GetMessage(i,msg,&len));
            if (msg->Severity == D3D12_MESSAGE_SEVERITY_CORRUPTION ||
                msg->Severity == D3D12_MESSAGE_SEVERITY_ERROR) {
                std::cerr << msg->pDescription << '\n';
                throw std::runtime_error("D3D12 debug error");
            }
        }
    }
};

struct Result { double prep, total; };
bool run_case(Context& c, uint32_t w, uint32_t h, unsigned reps) {
    if (!w || !h || w%8 || h%8) throw std::runtime_error("invalid dimensions");
    const size_t n = size_t(w)*h, bytes = n*4;
    const uint64_t pool = 2*uint64_t(bytes);
    if (pool > cap || !c.has_room(pool)) {
        std::cout << "SKIP " << w << 'x' << h << ": insufficient proposed pool room\n";
        return false;
    }
    std::vector<uint32_t> tiled(n);
    auto input = c.buffer(bytes, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON);
    auto output = c.buffer(bytes, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON, true);
    auto upload = c.buffer(bytes, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
    auto readback = c.buffer(bytes, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
    void* mapped = nullptr;
    D3D12_RANGE no_read{0,0};
    HR(upload->Map(0, &no_read, &mapped));
    auto* staging = static_cast<uint32_t*>(mapped);
    auto execute = [&](bool gpu, uint32_t seed) -> Result {
        auto start = Clock::now();
        if (gpu) std::memcpy(staging, tiled.data(), bytes);
        else for (uint32_t y=0;y<h;++y) for (uint32_t x=0;x<w;++x)
            staging[size_t(y)*w+x] = tiled[tiled_index(x,y,w)];
        const double prep = elapsed(start);
        c.begin();
        if (gpu) {
            c.transition(input.Get(), D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
            c.list->CopyBufferRegion(input.Get(),0,upload.Get(),0,bytes);
            c.transition(input.Get(), D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            c.transition(output.Get(), D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            c.list->SetComputeRootSignature(c.root.Get());
            c.list->SetPipelineState(c.pipeline.Get());
            c.list->SetComputeRootShaderResourceView(0,input->GetGPUVirtualAddress());
            c.list->SetComputeRootUnorderedAccessView(1,output->GetGPUVirtualAddress());
            uint32_t dims[]{w,h};
            c.list->SetComputeRoot32BitConstants(2,2,dims,0);
            c.list->Dispatch((w+15)/16,(h+15)/16,1);
            c.transition(input.Get(), D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COMMON);
            c.transition(output.Get(), D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON);
        } else {
            c.transition(output.Get(), D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
            c.list->CopyBufferRegion(output.Get(),0,upload.Get(),0,bytes);
            c.transition(output.Get(), D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON);
        }
        c.finish();
        const double total = elapsed(start);
        // Readback is solely a correctness check; excluded from both timings.
        c.begin();
        c.transition(output.Get(), D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_SOURCE);
        c.list->CopyBufferRegion(readback.Get(),0,output.Get(),0,bytes);
        c.transition(output.Get(), D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON);
        c.finish();
        D3D12_RANGE read{0,bytes};
        void* ptr=nullptr; HR(readback->Map(0,&read,&ptr));
        const auto* actual=static_cast<const uint32_t*>(ptr);
        size_t mismatch=n;
        for(size_t i=0;i<n;++i) if(actual[i]!=pattern(static_cast<uint32_t>(i),seed)) {mismatch=i;break;}
        readback->Unmap(0,&no_read);
        if(mismatch!=n) {
            std::cerr << "Mismatch at " << mismatch << " GPU=" << gpu << '\n';
            throw std::runtime_error("detile output mismatch");
        }
        return {prep,total};
    };
    std::cout << "case=" << w << 'x' << h << " device_pool_MiB=" << double(pool)/MiB << '\n';
    std::vector<double> cpu,gpu;
    for(unsigned rep=0; rep<=reps; ++rep) {
        // Different inputs per repetition catch stale outputs; identical A/B input.
        uint32_t seed=0x5eeda123u+rep*0x9e3779b9u;
        for(uint32_t y=0;y<h;++y) for(uint32_t x=0;x<w;++x)
            tiled[tiled_index(x,y,w)] = pattern(y*w+x,seed);
        for(unsigned j=0;j<2;++j) {
            bool g=((rep+j)%2)!=0;
            auto r=execute(g,seed);
            if(rep) (g?gpu:cpu).push_back(r.total);
            std::cout << (rep?"sample":"warmup") << " rep=" << rep << " mode=" << (g?"gpu":"cpu")
                      << " cpu_prep_ms=" << r.prep << " end_to_end_ms=" << r.total << " verified=1\n";
        }
    }
    upload->Unmap(0,nullptr);
    std::sort(cpu.begin(),cpu.end()); std::sort(gpu.begin(),gpu.end());
    std::cout << "median_cpu_ms=" << cpu[cpu.size()/2] << " median_gpu_ms=" << gpu[gpu.size()/2] << '\n';
    return true;
}

int main(int argc,char** argv) {
    try {
        bool warp=false, smoke=false, debug=false;
        for(int i=1;i<argc;++i) {
            std::string arg=argv[i];
            if(arg=="--warp") warp=true;
            else if(arg=="--smoke") smoke=true;
            else if(arg=="--debug") debug=true;
            else throw std::runtime_error("usage: detile-bench [--warp] [--smoke] [--debug]");
        }
        Context c(warp,debug);
        std::cout << std::fixed << std::setprecision(3);
        unsigned passed=0, skipped=0;
        auto run=[&](uint32_t w,uint32_t h,unsigned reps){ if(run_case(c,w,h,reps)) ++passed; else ++skipped; };
        // Non-16-aligned but tile-aligned dimensions exercise shader bounds.
        run(24,40,3); run(512,256,3);
        if(!smoke) {
            run(4096,2048,3); // 64 MiB device pool
            run(4096,4096,3); // 128 MiB
            run(8192,4096,3); // 256 MiB
        }
        c.check_debug(debug);
        std::cout << "passed=" << passed << " skipped=" << skipped << " backend=" << (warp?"WARP":"hardware") << '\n';
        return passed ? (skipped ? 2 : 0) : 3;
    } catch(const std::exception& e) { std::cerr << "FAIL: " << e.what() << '\n'; return 1; }
}
