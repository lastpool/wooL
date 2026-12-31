//! Scalar buffer loads read together (`WOOL_JOINED_LOADS`, [`super::lower::joined_loads`]):
//! the switch's values, the loads the translation makes with and without it, and (on Windows)
//! the same dwords read on the host GPU and on WARP either way, at a view's end included.

use super::lower::{TEST_JOINED_LOADS, joined_loads_value};

#[test]
fn switch_values() {
    assert_eq!(joined_loads_value("1"), Some(true));
    assert_eq!(joined_loads_value(" 1 "), Some(true));
    assert_eq!(joined_loads_value(""), Some(false));
    assert_eq!(joined_loads_value("0"), Some(false));
    for other in ["on", "2", "yes", "true", "x"] {
        assert_eq!(joined_loads_value(other), None, "{other}");
    }
}

/// Runs `f` with [`super::lower::joined_loads`] as `on` on this thread.
fn with_joined<R>(on: bool, f: impl FnOnce() -> R) -> R {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_JOINED_LOADS.set(None);
        }
    }
    let _reset = Reset;
    TEST_JOINED_LOADS.set(Some(on));
    f()
}

#[cfg(windows)]
mod gpu {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::core::Interface;

    use super::with_joined;
    use crate::emit::HostShader;
    use super::super::host::Host;
    use crate::native::{ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource};
    use crate::{io, ir, resource, structure};

    const S_ENDPGM: u32 = 0xBF81_0000;
    /// The view the loads read: dwords 0x1000 + their index, 40 of them (160 bytes) in view.
    const VIEW_DWORDS: u32 = 40;

    /// Where the loads' descriptor comes from, and so which lowering reads them.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Path {
        /// A table's buffer view (`ResourceType::Srv`): `smem`'s raw view path.
        TableView,
        /// A table's constant view (`ResourceType::Cbv`), at a computed offset: `constants_dword`.
        TableConstants,
        /// A descriptor picked from the view heap by its byte (`ResourceHeap`): the stride's pick.
        Heap,
        /// A table's constant view read per lane (`buffer_load_dword{x}` with `offen`): the
        /// per-lane constant buffer read through `constants_dword`.
        LaneConstants,
    }

    impl Path {
        const ALL: [Path; 4] = [Path::TableView, Path::TableConstants, Path::Heap, Path::LaneConstants];

        /// The load sizes the path's instruction has.
        fn counts(self) -> &'static [u32] {
            match self {
                Path::LaneConstants => &[2, 3, 4],
                _ => &[2, 4, 8, 16],
            }
        }
    }

    /// SOP1 `s_mov_b32 sdst, src0`.
    const fn s_mov_b32(sdst: u8, src0: u8) -> u32 {
        0xBE80_0000 | (sdst as u32) << 16 | 0x03 << 8 | src0 as u32
    }

    /// SMEM `op s[dst..], s[base:base+1 or +3], imm` (soffset null), or with `soffset` an SGPR.
    const fn smem(op: u32, dst: u8, base: u8, imm: u32, soffset: Option<u8>) -> [u32; 2] {
        let so = match soffset {
            Some(s) => s as u32,
            None => 125,
        };
        [0x3D << 26 | op << 18 | (dst as u32) << 6 | (base as u32 >> 1), so << 25 | (imm & 0x1F_FFFF)]
    }

    /// VOP1 `v_mov_b32 vdst, src0` (`src0`: 0..105 an SGPR).
    const fn v_mov_b32(vdst: u8, src0: u16) -> u32 {
        0x7E00_0000 | (vdst as u32) << 17 | 0x001 << 9 | (src0 as u32 & 0x1FF)
    }

    /// MUBUF `op vdata, vaddr, s[srsrc:srsrc+3], 0 offen` (the byte in `vaddr`).
    const fn mubuf_offen(op: u32, vdata: u8, vaddr: u8, srsrc: u8) -> [u32; 2] {
        [0x38 << 26 | (op & 0x7F) << 18 | 1 << 12, 0x80 << 24 | ((srsrc as u32 >> 2) & 0x1F) << 16 | (vdata as u32) << 8 | vaddr as u32]
    }

    /// MUBUF `buffer_store_dword vdata, off, s[srsrc:srsrc+3], 0 offset:byte_off`.
    const fn buffer_store_dword(vdata: u8, srsrc: u8, byte_off: u16) -> [u32; 2] {
        [
            0x38 << 26 | 0x1C << 18 | (byte_off as u32 & 0xFFF),
            0x80 << 24 | ((srsrc as u32 >> 2) & 0x1F) << 16 | (vdata as u32) << 8,
        ]
    }

    /// A one-thread console compute program: root constants `s0..s3`, the table in `s4`
    /// (`s[8:11]` its first descriptor, a raw buffer view the results go to), with `heap` the
    /// view heap's address in `s6` (`s7` 0). It loads the descriptor `path` names into
    /// `s[12:15]`, then `s_buffer_load_dword{x count}` `s[16..]` from it at the byte in `s0`
    /// (with [`Path::LaneConstants`] `buffer_load_dword{x count}` `v[16..]` at the byte in `v2`,
    /// which holds `s0`), and stores the dwords at bytes 0, 4, ... of the first view.
    fn build(path: Path, count: u32) -> HostShader {
        let lane = path == Path::LaneConstants;
        let op = match (lane, count) {
            (false, 1) => 0x08,
            (false, 2) => 0x09,
            (false, 4) => 0x0A,
            (false, 8) => 0x0B,
            (false, 16) => 0x0C,
            (true, 1) => 0x0C,
            (true, 2) => 0x0D,
            (true, 3) => 0x0F,
            (true, 4) => 0x0E,
            _ => panic!("count {count}"),
        };
        let heap = path == Path::Heap;
        let mut words = vec![s_mov_b32(5, 0x80)];
        words.extend(smem(0x02, 8, 4, 0, None)); // s_load_dwordx4 s[8:11], s[4:5], 0
        if heap {
            words.push(s_mov_b32(7, 0x80));
            words.extend(smem(0x02, 12, 6, 32, None)); // the heap's slot 1
        } else {
            words.extend(smem(0x02, 12, 4, 32, None)); // the table's second descriptor
        }
        if lane {
            words.push(v_mov_b32(2, 0));
            words.extend(mubuf_offen(op, 16, 2, 12));
            for k in 0..count {
                words.extend(buffer_store_dword(16 + k as u8, 8, (4 * k) as u16));
            }
        } else {
            words.extend(smem(op, 16, 12, 0, Some(0)));
            for k in 0..count {
                words.push(v_mov_b32(1, 16 + k as u16));
                words.extend(buffer_store_dword(1, 8, (4 * k) as u16));
            }
        }
        words.push(S_ENDPGM);
        let used = |at: u32, kind: ResourceType| UsedResource {
            kind,
            root: RootType::Table,
            table_offset_dwords: at,
            lower_bound: at / 8,
            stride: 0,
            dwords: 4,
            user_data: 4,
            slot: 1,
        };
        let mut used_views = vec![used(0, ResourceType::Uav)];
        match path {
            Path::TableView => used_views.push(used(8, ResourceType::Srv)),
            Path::TableConstants | Path::LaneConstants => used_views.push(used(8, ResourceType::Cbv)),
            Path::Heap => {}
        }
        let mut layout = vec![
            RootParam { root: RootType::Constants, table_offset_dwords: 0, sgprs: 4, base_register: 0, user_data: 0, slot: 0 },
            RootParam { root: RootType::Table, table_offset_dwords: 0, sgprs: 1, base_register: 0, user_data: 4, slot: 1 },
        ];
        if heap {
            layout.push(RootParam { root: RootType::ResourceHeap, table_offset_dwords: 0, sgprs: 1, base_register: 0, user_data: 6, slot: 2 });
        }
        let native = NativeProgram {
            stage: HwStage::Cs,
            wave64: false,
            vgprs: 24,
            layout,
            used: used_views,
            io: StageIo::Cs(ComputeIo { rsrc2: (if heap { 8 } else { 5 }) << 1, threads: [1, 1, 1] }),
            code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
        };
        let p = ir::build(&native.code, native.wave64, native.vgprs).expect("ir::build");
        let st = structure::structure(&p).expect("structure");
        let res = resource::track(&p, &native.layout, native.stage, Some(&st)).expect("resource::track");
        let io = io::raise(&p, &native).expect("io::raise");
        let c = crate::dxbc::Container { digest: [0; 16], version: (0, 0), size: 0, parts: Vec::new(), raw: &[] };
        let shader = super::super::emit(&c, &native, &p, &st, &io, &res).expect("emit");
        if let Ok(mut v) = super::super::validator::Validator::load(super::super::validator::Validator::default_path().as_deref()) {
            let mut copy = shader.dxil.clone();
            v.validate(&mut copy).expect("DXIL validation failed");
        }
        shader
    }

    /// The raw buffer loads translating `path`'s load of `count` dwords makes, the switch as `on`.
    fn raw_loads(path: Path, count: u32, on: bool) -> usize {
        let (_, ops) = super::super::shader::recording(|| with_joined(on, || build(path, count)));
        ops.iter().filter(|o| *o == "rawBufferLoad.f32").count()
    }

    /// Off, one load a dword; on, one for each four, through every joined path; a load of one
    /// dword the same either way.
    #[test]
    fn a_load_of_several_dwords_is_one_load_for_each_four() {
        for path in Path::ALL {
            assert_eq!(raw_loads(path, 1, false), raw_loads(path, 1, true), "{path:?} x1");
            for &count in path.counts() {
                let (off, on) = (raw_loads(path, count, false), raw_loads(path, count, true));
                assert_eq!(off - on, (count - count.div_ceil(4)) as usize, "{path:?} x{count}: off {off}, on {on}");
            }
        }
    }

    fn device(warp: bool) -> Result<Host, String> {
        let err = |e: windows::core::Error| e.message().to_string();
        // SAFETY: plain D3D12/DXGI calls with valid out pointers.
        unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(err)?;
            let mut device: Option<ID3D12Device> = None;
            if warp {
                let adapter: IDXGIAdapter = factory.EnumWarpAdapter().map_err(err)?;
                D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).map_err(err)?;
            } else {
                D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device).map_err(err)?;
                if let Some(made) = &device
                    && let Ok(adapter) = factory.EnumAdapterByLuid::<IDXGIAdapter1>(made.GetAdapterLuid())
                    && let Ok(desc) = adapter.GetDesc1()
                    && (desc.Flags & 2 != 0 || (desc.VendorId == 0x1414 && desc.DeviceId == 0x8c))
                {
                    return Err("the default device is the software adapter".to_owned());
                }
            }
            let device = device.ok_or("no device")?;
            let mut sm = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_6 };
            device
                .CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, (&raw mut sm).cast(), size_of_val(&sm) as u32)
                .map_err(err)?;
            if sm.HighestShaderModel.0 < D3D_SHADER_MODEL_6_6.0 {
                return Err(format!("SM {:#x} only", sm.HighestShaderModel.0));
            }
            Ok(Host { device })
        }
    }

    fn buffer(device: &ID3D12Device, bytes: u64, heap: D3D12_HEAP_TYPE, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let props = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: if heap == D3D12_HEAP_TYPE_DEFAULT {
                D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
            } else {
                D3D12_RESOURCE_FLAG_NONE
            },
            ..Default::default()
        };
        let mut r: Option<ID3D12Resource> = None;
        // SAFETY: valid descriptions and out pointer.
        unsafe { device.CreateCommittedResource(&props, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut r) }
            .expect("CreateCommittedResource");
        r.expect("a buffer")
    }

    fn transition(r: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: a borrowed pointer the barrier never releases.
                    pResource: unsafe { std::mem::transmute_copy(r) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: from,
                    StateAfter: to,
                }),
            },
        }
    }

    /// Runs `shader` (from [`build`], `count` dwords) once for each byte in `offsets` (root
    /// constant 0) on `host`: heap slot 0 the raw view the results go to, slot 1 a raw shader
    /// resource view of [`VIEW_DWORDS`] dwords holding `0x1000 + index`, of a buffer that holds
    /// more beyond it. The table's list (t252) names slots 0 and 1; the host's table of strides
    /// marks slot 1 a buffer view. The `count` dwords stored, per offset.
    fn run(host: &Host, shader: &HostShader, count: u32, offsets: &[u32]) -> Result<Vec<Vec<u32>>, String> {
        let (root, pso) = host.compute_pipeline(shader)?;
        let device = &host.device;
        let e = |e: windows::core::Error| e.to_string();
        // SAFETY: D3D12 calls on live objects with valid descriptions; the list's resources
        // outlive its execution (waited for below).
        unsafe {
            let queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })
                .map_err(e)?;
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).map_err(e)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None).map_err(e)?;
            let target = buffer(device, 256, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            let zeros = buffer(device, 1 << 16, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON);
            let back = buffer(device, 64 * offsets.len().max(1) as u64, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
            let upload = buffer(device, 1024, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            let mut p = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut p)).map_err(e)?;
            for i in 0..256usize {
                p.cast::<u32>().add(i).write(0x1000 + i as u32);
            }
            upload.Unmap(0, None);
            let source = buffer(device, 1024, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON);
            let heap: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 4,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(e)?;
            // (the root signature indexes the sampler heap too: one must be bound)
            let samplers: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER,
                    NumDescriptors: 1,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(e)?;
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let cpu = heap.GetCPUDescriptorHandleForHeapStart();
            let at = |k: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + k * step };
            let out_view = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: DXGI_FORMAT_R32_TYPELESS,
                ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_UAV { FirstElement: 0, NumElements: 64, Flags: D3D12_BUFFER_UAV_FLAG_RAW, ..Default::default() },
                },
            };
            device.CreateUnorderedAccessView(&target, None, Some(&out_view), at(0));
            let in_view = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R32_TYPELESS,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_SRV {
                        FirstElement: 0,
                        NumElements: VIEW_DWORDS,
                        Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                        ..Default::default()
                    },
                },
            };
            device.CreateShaderResourceView(&source, Some(&in_view), at(1));
            // the table's list: the descriptor at table byte b is the view at the slot in dword b / 32
            let lists = buffer(device, 256, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            let mut p = std::ptr::null_mut();
            lists.Map(0, None, Some(&mut p)).map_err(e)?;
            std::ptr::write_bytes(p.cast::<u8>(), 0, 256);
            p.cast::<u32>().add(1).write(1);
            lists.Unmap(0, None);
            // the host's table of strides by slot: slot 1 a buffer view
            let strides = buffer(device, 1 << 16, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            let mut p = std::ptr::null_mut();
            strides.Map(0, None, Some(&mut p)).map_err(e)?;
            std::ptr::write_bytes(p.cast::<u8>(), 0, 1 << 16);
            p.cast::<u32>().add(1).write(4);
            strides.Unmap(0, None);
            list.CopyBufferRegion(&source, 0, &upload, 0, 1024);
            list.ResourceBarrier(&[transition(
                &source,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            )]);
            list.SetDescriptorHeaps(&[Some(heap.clone()), Some(samplers.clone())]);
            list.SetComputeRootSignature(&root);
            list.SetPipelineState(&pso);
            let mut views: Vec<(u8, u8)> = shader
                .root_cbvs
                .iter()
                .map(|&r| (r, 0))
                .chain(shader.root_srvs.iter().map(|&r| (r, 1)))
                .chain(shader.root_uavs.iter().map(|&r| (r, 2)))
                .collect();
            views.sort_unstable();
            views.dedup();
            let zero_va = zeros.GetGPUVirtualAddress();
            let mut scratch = Vec::new();
            for (k, &(slot, kind)) in views.iter().enumerate() {
                let param = 1 + k as u32;
                match kind {
                    0 => list.SetComputeRootConstantBufferView(param, zero_va),
                    1 if slot == super::super::SLOT_TABLES => list.SetComputeRootShaderResourceView(param, lists.GetGPUVirtualAddress()),
                    1 if slot == super::super::SLOT_STRIDES => {
                        list.SetComputeRootShaderResourceView(param, strides.GetGPUVirtualAddress())
                    }
                    1 => list.SetComputeRootShaderResourceView(param, zero_va),
                    _ => {
                        let b = buffer(device, 1 << 16, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                        list.SetComputeRootUnorderedAccessView(param, b.GetGPUVirtualAddress());
                        scratch.push(b);
                    }
                }
            }
            let dwords = shader.user_data_dwords().max(1) as usize;
            for (i, &offset) in offsets.iter().enumerate() {
                let mut ud = vec![0u32; dwords];
                for u in &shader.user_data {
                    ud[u.index as usize] = match (u.root, u.slot) {
                        (RootType::Constants, 0) if u.dword == 0 => offset,
                        (RootType::Constants, 0) | (RootType::Table, 1) | (RootType::ResourceHeap, 2) => 0,
                        (RootType::Other(crate::emit::USER_ZERO), 0) => 0,
                        other => return Err(format!("unexpected user data {other:?}")),
                    };
                }
                list.SetComputeRoot32BitConstants(0, ud.len() as u32, ud.as_ptr().cast(), 0);
                list.Dispatch(1, 1, 1);
                list.ResourceBarrier(&[transition(&target, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                list.CopyBufferRegion(&back, 64 * i as u64, &target, 0, u64::from(4 * count));
                list.ResourceBarrier(&[transition(&target, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
            }
            list.Close().map_err(e)?;
            queue.ExecuteCommandLists(&[Some(list.cast().map_err(e)?)]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(e)?;
            queue.Signal(&fence, 1).map_err(e)?;
            let start = std::time::Instant::now();
            while fence.GetCompletedValue() < 1 {
                if let Err(x) = device.GetDeviceRemovedReason() {
                    return Err(format!("device removed: {x}"));
                }
                if start.elapsed().as_secs() > 60 {
                    return Err("the dispatches did not complete".to_owned());
                }
                std::thread::yield_now();
            }
            let mut p = std::ptr::null_mut();
            back.Map(0, None, Some(&mut p)).map_err(e)?;
            let out = (0..offsets.len())
                .map(|i| std::slice::from_raw_parts(p.cast::<u32>().add(16 * i), count as usize).to_vec())
                .collect();
            back.Unmap(0, None);
            Ok(out)
        }
    }

    /// What the console reads for dword `k` of a load at byte `offset` of the view: its dword
    /// where the view holds it (`0x1000 + index`), else 0.
    fn console(offset: u32, k: u32) -> u32 {
        match offset.checked_add(4 * k) {
            Some(b) if b / 4 < VIEW_DWORDS => 0x1000 + b / 4,
            _ => 0,
        }
    }

    /// The same dwords off and on, on the hardware adapter and on WARP, through every joined
    /// path and load size, at offsets in the view, across its end (1, 2 and 3 dwords out), past
    /// it, at the 2 GiB bound and within a load of 2^32; and the console's dwords there. Near
    /// 2^32 one load a dword adds `4k` in 32 bits and wraps onto the view's first dwords, which
    /// a joined load does not: there the joined dwords are the console's (0), not today's.
    #[test]
    fn joined_loads_read_the_same_dwords_on_the_host_gpu() {
        let offsets = [0, 4, 12, 16, 100, 4 * VIEW_DWORDS - 16, 4 * VIEW_DWORDS - 12, 4 * VIEW_DWORDS - 8, 4 * VIEW_DWORDS - 4, 4 * VIEW_DWORDS, 4 * VIEW_DWORDS + 40, 0x7FFF_FFC0, 0xFFFF_FFF8, 0xFFFF_FFC8];
        let _one = super::super::host::GPU_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut wrong = Vec::new();
        let mut ran = 0;
        for (backend, warp) in [("hardware", false), ("warp", true)] {
            let host = match device(warp) {
                Ok(host) => host,
                Err(e) => {
                    eprintln!("{backend}: no SM 6.6 device ({e}); skipped");
                    continue;
                }
            };
            ran += 1;
            for path in Path::ALL {
                for &count in path.counts() {
                    let off = with_joined(false, || build(path, count));
                    let on = with_joined(true, || build(path, count));
                    let a = run(&host, &off, count, &offsets).unwrap_or_else(|e| panic!("{backend} {path:?} x{count} off: {e}"));
                    let b = run(&host, &on, count, &offsets).unwrap_or_else(|e| panic!("{backend} {path:?} x{count} on: {e}"));
                    for ((&offset, a), b) in offsets.iter().zip(&a).zip(&b) {
                        let want: Vec<u32> = (0..count).map(|k| console(offset, k)).collect();
                        let wraps = offset.checked_add(4 * (count - 1)).is_none();
                        let line = format!("{backend} {path:?} x{count} at {offset:#x}: off {a:x?}, on {b:x?}, console {want:x?}");
                        if !wraps {
                            if a != b {
                                wrong.push(format!("off and on differ: {line}"));
                            }
                            if b != &want {
                                wrong.push(format!("not the console's dwords: {line}"));
                            }
                            continue;
                        }
                        eprintln!("(within a load of 2^32) {line}");
                        // A run whose first dword's byte passed 2^32 reads what one load a
                        // dword does there; the other dwords of a run are the console's.
                        for k in 0..count as usize {
                            let first = (k - k % 4) as u32;
                            let wrapped = offset.checked_add(4 * first).is_none();
                            let ok = if wrapped { b[k] == a[k] } else { b[k] == want[k] };
                            if !ok {
                                wrong.push(format!("dword {k}: {line}"));
                            }
                        }
                    }
                }
            }
        }
        assert!(ran > 0, "no SM 6.6 device");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
