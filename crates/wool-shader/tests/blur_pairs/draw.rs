//! The two blurs drawn on the host's device: a view of few pairs with other numbers behind it, 29.0
//! among them, against the sums the console's range check gives. The vertex program is compiled by
//! the `dxc` in PATH.

use std::mem::ManuallyDrop;
use std::process::Command;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;
use wool_shader::emit::host::{Host, stub_vs};
use wool_shader::RootType;
use wool_shader::emit::{HostShader, SHIFT_PACK_SHIFT, SLOT_TABLES, USER_PROMOTED_SRV_SHIFTS, translate};

use super::{BLURS, LAST, TITLE_NULL, as_the_host, stored, without_the_entry};

/// The texture's and the target's width and height.
const SIDE: usize = 64;
/// The bytes of a row of both: 16 a texel, on 256.
const PITCH: usize = SIDE * 16;
/// The slots of the texture and of the pairs' own view.
const TEXTURE: u32 = 1;
const PAIRS: u32 = 2;
/// Past the heap's own slots, those of the root tables: the stage's lists, and the pairs' view.
const LISTS: u32 = LAST + 1;
const PAIRS_TABLE: u32 = LAST + 2;
/// Where the pairs and the constants lie in the title's memory.
const PAIRS_AT: usize = 0x100;
const CONSTANTS_AT: usize = 0x400;
const MEMORY_BYTES: usize = 0x1000;
/// Where the table's list lies in the stage's lists.
const LIST_AT: usize = 64;
/// The title's count.
const COUNT: usize = 7;

/// The seven pairs from the view's start on. Two weights of a quarter each side add up to 1; what
/// follows them is what a read past a view of two finds.
const NUMBERS: [[f32; 2]; COUNT] =
    [[0.0, 0.25], [1.0, 0.25], [3.0, 29.0], [0.0, 0.5], [2.0, 0.25], [0.0, 1.0], [1.0, 1.0]];

/// The pairs' view the host gives.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    /// From its first byte on, without the title's end: what follows it can be read.
    Endless,
    /// A raw view that ends where the title's does, and begins `shift` bytes early.
    Slot { shift: usize },
}

#[derive(Clone, Copy, Debug)]
struct Case {
    named: Named,
    /// The pairs the view holds.
    records: usize,
}

type Texel = [f32; 4];

/// The decoration: opaque in the middle, and all but clear around it.
fn texture() -> Vec<Texel> {
    let inside = |v: usize| (24..40).contains(&v);
    (0..SIDE * SIDE)
        .map(|i| [0.75, 0.25, 0.5, if inside(i % SIDE) && inside(i / SIDE) { 1.0 } else { 1.0 / 32.0 }])
        .collect()
}

/// The sums over the first `pairs` pairs, as the console has them for a view of so many.
fn expected(texture: &[Texel], vertical: bool, pairs: usize) -> Vec<Texel> {
    let clamp = |v: i32| v.clamp(0, SIDE as i32 - 1) as usize;
    (0..SIDE * SIDE)
        .map(|i| {
            let (x, y) = ((i % SIDE) as i32, (i / SIDE) as i32);
            let mut sum = [0.0f32; 4];
            for [offset, weight] in &NUMBERS[..pairs] {
                for side in [*offset as i32, -*offset as i32] {
                    let (x, y) = if vertical { (x, y + side) } else { (x + side, y) };
                    let t = texture[clamp(y) * SIDE + clamp(x)];
                    for k in 0..3 {
                        sum[k] += t[k] * t[3] * weight;
                    }
                    sum[3] += t[3] * weight;
                }
            }
            match sum[3] {
                0.0 => [0.0; 4],
                a => [sum[0] / a, sum[1] / a, sum[2] / a, a],
            }
        })
        .collect()
}

/// The first texel further from `b` than the arithmetic of both sides explains.
fn differs(a: &[Texel], b: &[Texel]) -> Option<String> {
    let far = |x: f32, y: f32| x.is_nan() || (x - y).abs() > 2e-3 * y.abs().max(1.0);
    let at = a.iter().zip(b).position(|(a, b)| (0..4).any(|k| far(a[k], b[k])))?;
    Some(format!("({}, {}): {:?}, not {:?}", at % SIDE, at / SIDE, a[at], b[at]))
}

/// A triangle over the whole target, with the texture's coordinates.
fn vertex_program() -> Vec<u8> {
    const TEXT: &str = "void main(uint id : SV_VertexID, out float4 at : SV_Position, out float2 uv : TEXCOORD0)\n\
        { uv = float2(id == 1 ? 2 : 0, id == 2 ? 2 : 0); at = float4(uv.x * 2 - 1, 1 - uv.y * 2, 0, 1); }\n";
    let base = std::env::temp_dir().join(format!("wool-blur-pairs-{}", std::process::id()));
    let (hlsl, dxil) = (base.with_extension("hlsl"), base.with_extension("dxil"));
    std::fs::write(&hlsl, TEXT).unwrap();
    let out = Command::new("dxc").args(["-T", "vs_6_6", "-E", "main", "-Fo"]).arg(&dxil).arg(&hlsl).output();
    let made = std::fs::read(&dxil);
    let _ = (std::fs::remove_file(&hlsl), std::fs::remove_file(&dxil));
    let out = out.expect("run dxc from PATH");
    assert!(out.status.success(), "dxc: {}", String::from_utf8_lossy(&out.stderr));
    made.unwrap()
}

struct Stand {
    host: Host,
    queue: ID3D12CommandQueue,
    vertex: Vec<u8>,
}

impl Stand {
    fn new() -> Self {
        let host = Host::new().unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        // SAFETY: the description lives through the call.
        let queue = unsafe { host.device.CreateCommandQueue(&desc) }.unwrap();
        Self { host, queue, vertex: vertex_program() }
    }

    fn resource(&self, heap: D3D12_HEAP_TYPE, desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let heap = D3D12_HEAP_PROPERTIES { Type: heap, CreationNodeMask: 1, VisibleNodeMask: 1, ..Default::default() };
        let mut out = None;
        // SAFETY: the descriptions are initialized and the output pointer is valid.
        unsafe { self.host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut out) }.unwrap();
        out.unwrap()
    }

    fn buffer(&self, heap: D3D12_HEAP_TYPE, bytes: usize) -> ID3D12Resource {
        let state = if heap == D3D12_HEAP_TYPE_READBACK {
            D3D12_RESOURCE_STATE_COPY_DEST
        } else {
            D3D12_RESOURCE_STATE_GENERIC_READ
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes as u64,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        self.resource(heap, &desc, state)
    }

    fn filled(&self, bytes: &[u8]) -> ID3D12Resource {
        let made = self.buffer(D3D12_HEAP_TYPE_UPLOAD, bytes.len());
        // SAFETY: an upload buffer of that many bytes, not submitted yet.
        unsafe {
            let mut at = std::ptr::null_mut();
            made.Map(0, None, Some(&mut at)).unwrap();
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
            made.Unmap(0, None);
        }
        made
    }

    fn image(&self, flags: D3D12_RESOURCE_FLAGS, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: SIDE as u64,
            Height: SIDE as u32,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: flags,
            ..Default::default()
        };
        self.resource(D3D12_HEAP_TYPE_DEFAULT, &desc, state)
    }

    /// The view heap of a run: the texture, the pairs' own view, the view of all the memory, null
    /// raw views elsewhere, and past them what the root tables show.
    fn views(&self, case: Case, start: usize, memory: &ID3D12Resource, texture: &ID3D12Resource, lists: &ID3D12Resource) -> ID3D12DescriptorHeap {
        let device = &self.host.device;
        let raw = |first: usize, bytes: usize| D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_SRV {
                    FirstElement: first as u64 / 4,
                    NumElements: bytes as u32 / 4,
                    StructureByteStride: 0,
                    Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                },
            },
        };
        // SAFETY: every slot written lies in the heap, and the resources live to the run's end.
        unsafe {
            let heap: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: PAIRS_TABLE + 1,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    ..Default::default()
                })
                .unwrap();
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let first = heap.GetCPUDescriptorHandleForHeapStart().ptr;
            for slot in 0..=PAIRS_TABLE {
                let at = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: first + slot as usize * step };
                let bytes = case.records * 8;
                match slot {
                    TEXTURE => device.CreateShaderResourceView(texture, None, at),
                    LISTS => device.CreateShaderResourceView(lists, Some(&raw(0, 256)), at),
                    PAIRS_TABLE if case.named == Named::Endless => {
                        device.CreateShaderResourceView(memory, Some(&raw(start, MEMORY_BYTES - start)), at);
                    }
                    PAIRS | PAIRS_TABLE if bytes > 0 => {
                        let shift = start % 16;
                        device.CreateShaderResourceView(memory, Some(&raw(start - shift, shift + bytes)), at);
                    }
                    _ if slot == TITLE_NULL + 1 => {
                        device.CreateShaderResourceView(memory, Some(&raw(0, MEMORY_BYTES)), at);
                    }
                    _ => device.CreateShaderResourceView(None, Some(&raw(0, 16)), at),
                }
            }
            heap
        }
    }

    fn draw(&self, pixel: &HostShader, case: Case, vertical: bool) -> Vec<Texel> {
        let device = &self.host.device;
        let mut vs = stub_vs(pixel).unwrap();
        vs.dxil.clone_from(&self.vertex);
        let (root, pso) = self.host.pipeline(&vs, pixel).unwrap();

        // The title's memory: the pairs with what follows them, and the constants.
        let (start, shift) = match case.named {
            Named::Endless => (PAIRS_AT, 0),
            Named::Slot { shift } => (PAIRS_AT + shift, shift as u32),
        };
        let mut memory = vec![0u8; MEMORY_BYTES];
        let mut put = |at: usize, word: u32| memory[at..at + 4].copy_from_slice(&word.to_le_bytes());
        for (i, x) in NUMBERS.as_flattened().iter().enumerate() {
            put(start + 4 * i, x.to_bits());
        }
        put(CONSTANTS_AT + if vertical { 4 } else { 0 }, (1.0 / SIDE as f32).to_bits());
        put(CONSTANTS_AT + 8, COUNT as u32);
        let memory = self.filled(&memory);
        let texels: Vec<u8> = texture().as_flattened().iter().flat_map(|x| x.to_le_bytes()).collect();
        let source = self.filled(&texels);
        let image = self.image(D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
        let target = self.image(D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_STATE_RENDER_TARGET);
        let back = self.buffer(D3D12_HEAP_TYPE_READBACK, PITCH * SIDE);

        // How the program takes the pairs: as a slot of the heap, by the table's list, whose word
        // carries the bytes the view begins early by; or as a root table of its own, with those
        // bytes in a user-data dword (two bits a register, the raw views' from the top down).
        let by_slot = pixel.slot_views == [(0, 0)];
        let mut lists = vec![0u8; 256];
        let word = PAIRS | (shift >> 2) << SHIFT_PACK_SHIFT;
        for (i, word) in [word, TEXTURE, TITLE_NULL].into_iter().enumerate() {
            lists[LIST_AT + 4 * i..LIST_AT + 4 * i + 4].copy_from_slice(&word.to_le_bytes());
        }
        let lists = self.filled(&lists);
        let mut user_data = vec![0u32; pixel.user_data_dwords().max(1) as usize];
        let [u] = pixel.user_data[..] else { panic!("{:?}", pixel.user_data) };
        assert_eq!((u.slot, u.dword), (0, 0));
        user_data[u.index as usize] = if by_slot {
            // An endless view is no view the host gives such a program.
            assert_ne!(case.named, Named::Endless);
            assert_eq!(u.root, RootType::Table);
            assert!(pixel.packed_shifts);
            8 * LIST_AT as u32
        } else {
            assert!(pixel.slot_views.is_empty());
            assert_eq!(u.root, RootType::Other(USER_PROMOTED_SRV_SHIFTS));
            (shift >> 2) << 30
        };
        // The root parameters behind the two stages' constants: the title's constants, the lists,
        // then the program's own tables in the order it names them.
        assert_eq!(pixel.root_cbvs, [128]);
        assert_eq!(pixel.promoted_cbvs, [(128, 0, 2)], "the constants");
        assert_eq!(pixel.root_srvs, if by_slot { &[SLOT_TABLES][..] } else { &[][..] });
        assert!(pixel.root_uavs.is_empty() && pixel.promoted_srvs.is_empty() && pixel.promoted_bundle == 0);
        assert!(pixel.promoted_samplers.is_empty() && pixel.promoted_table_uavs.is_empty());
        let mut tables: Vec<u32> = pixel.root_srvs.iter().map(|_| LISTS).collect();
        tables.extend(pixel.promoted_table_srvs.iter().map(|&(_, slot, entry, _)| {
            assert_eq!(slot, 0);
            [PAIRS_TABLE, TEXTURE][entry as usize]
        }));
        let heap = self.views(case, start, &memory, &image, &lists);

        // SAFETY: everything recorded lives until the fence, and each resource is in the state given.
        unsafe {
            let targets: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: 1,
                    ..Default::default()
                })
                .unwrap();
            let rtv = targets.GetCPUDescriptorHandleForHeapStart();
            device.CreateRenderTargetView(&target, None, rtv);
            let allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, &pso).unwrap();
            copy(&list, (&source, true), (&image, false));
            transition(&list, &image, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            list.SetDescriptorHeaps(&[Some(heap.clone())]);
            list.SetGraphicsRootSignature(&root);
            list.SetGraphicsRoot32BitConstants(1, user_data.len() as u32, user_data.as_ptr().cast(), 0);
            list.SetGraphicsRootConstantBufferView(2, memory.GetGPUVirtualAddress() + CONSTANTS_AT as u64);
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            let first = heap.GetGPUDescriptorHandleForHeapStart().ptr;
            for (i, slot) in tables.iter().enumerate() {
                let at = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: first + u64::from(slot * step) };
                list.SetGraphicsRootDescriptorTable(3 + i as u32, at);
            }
            let side = SIDE as i32;
            list.RSSetViewports(&[D3D12_VIEWPORT {
                Width: SIDE as f32,
                Height: SIDE as f32,
                MaxDepth: 1.0,
                ..Default::default()
            }]);
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: side, bottom: side }]);
            // (a value no sum gives, for a texel nothing draws)
            list.ClearRenderTargetView(rtv, &[-5.0; 4], None);
            list.OMSetRenderTargets(1, Some(&rtv), false, None);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.DrawInstanced(3, 1, 0, 0);
            transition(&list, &target, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE);
            copy(&list, (&target, false), (&back, true));
            list.Close().unwrap();
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            self.queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            self.queue.Signal(&fence, 1).unwrap();
            let limit = Instant::now() + Duration::from_secs(30);
            while fence.GetCompletedValue() == 0 {
                assert!(Instant::now() < limit, "{case:?}: the draw does not end");
                std::thread::sleep(Duration::from_millis(1));
            }
            device.GetDeviceRemovedReason().unwrap();
            let mut at = std::ptr::null_mut();
            back.Map(0, None, Some(&mut at)).unwrap();
            let out = std::slice::from_raw_parts(at.cast::<Texel>(), SIDE * SIDE).to_vec();
            back.Unmap(0, None);
            out
        }
    }
}

/// Copies a texture from or to a buffer of its rows (`true`: the resource is the buffer).
fn copy(list: &ID3D12GraphicsCommandList, from: (&ID3D12Resource, bool), to: (&ID3D12Resource, bool)) {
    let side = |(resource, rows): (&ID3D12Resource, bool)| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed; the caller holds the resource until the list has run.
        pResource: unsafe { std::mem::transmute_copy(resource) },
        Type: if rows { D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT } else { D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX },
        Anonymous: if rows {
            D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                        Width: SIDE as u32,
                        Height: SIDE as u32,
                        Depth: 1,
                        RowPitch: PITCH as u32,
                    },
                },
            }
        } else {
            D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 }
        },
    };
    // SAFETY: both are live and in the states the copy asks for.
    unsafe { list.CopyTextureRegion(&side(to), 0, 0, 0, &side(from), None) };
}

fn transition(
    list: &ID3D12GraphicsCommandList,
    resource: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) {
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: borrowed; the caller holds the resource until the list has run.
                pResource: ManuallyDrop::new(unsafe { std::mem::transmute_copy(resource) }),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
        ..Default::default()
    };
    // SAFETY: the resource is live and in the state named.
    unsafe { list.ResourceBarrier(&[barrier]) };
}

/// The old translation shows the fault, and only where the view has no end; the new one gives the
/// console's sums for a short view, a view that begins between two sixteens of bytes, a full view
/// and an empty one.
#[test]
#[ignore = "requires a D3D12 device, dxc in PATH and the title's stored programs (WOOL_STORED_SHADERS)"]
fn the_blurs_drawn_match_the_console() {
    as_the_host();
    let all = stored();
    let stand = Stand::new();
    let texture = texture();
    let slot = Named::Slot { shift: 0 };
    for (hash, vertical) in [(BLURS[0], false), (BLURS[1], true)] {
        let container = &all.iter().find(|p| p.0 == hash).unwrap_or_else(|| panic!("{hash:016x} is not stored")).1;
        let new = translate(container).unwrap();
        let old = translate(&without_the_entry(container)).unwrap();
        let sums = |pairs: usize| expected(&texture, vertical, pairs);
        let check = |what: &str, pixel: &HostShader, named: Named, records: usize, pairs: usize| {
            let case = Case { named, records };
            let got = stand.draw(pixel, case, vertical);
            if let Some(off) = differs(&got, &sums(pairs)) {
                panic!("{hash:016x}, {what}, {case:?}: {off}");
            }
            let least = got.iter().map(|t| t[3]).fold(f32::INFINITY, f32::min);
            eprintln!("{hash:016x} {what}, {case:?}: the sums of {pairs} pairs, least alpha {least:.4}");
            least
        };
        // The fault: the seven pairs, five of them not the view's. The alpha is past 1 over the
        // whole target where the console leaves 1/32 around the decoration.
        let least = check("before", &old, Named::Endless, 2, COUNT);
        assert!(least > 1.0, "{hash:016x}: the fault does not show");
        // The same program through a view that ends: it is the view's end that is missing.
        check("before", &old, slot, 2, 2);
        let least = check("after", &new, slot, 2, 2);
        assert!((least - 1.0 / 32.0).abs() < 1e-3);
        check("after", &new, Named::Slot { shift: 8 }, 2, 2);
        check("before", &old, Named::Endless, COUNT, COUNT);
        check("after", &new, slot, COUNT, COUNT);
        check("after", &new, slot, 0, 0);
    }
}
