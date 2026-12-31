//! What the layer and the launcher take from the card's identity, so that
//! both say the same.

/// NVIDIA's PCI vendor number.
const NVIDIA: u32 = 0x10DE;

/// The DLSS preset asked for where the player chose none: M on NVIDIA's
/// cards of the RTX 40 and 50 generations, K on every other and where the
/// card is not known. `vendor`, `device` and `name` as DXGI describes the
/// adapter.
pub fn default_dlss_preset(vendor: u32, device: u32, name: &str) -> &'static str {
    if vendor == NVIDIA && rtx_40_or_50(device, name) { "M" } else { "K" }
}

/// Whether the NVIDIA card is of the RTX 40 (Ada) or 50 (Blackwell)
/// generation: desktop, laptop and workstation cards alike. By its PCI device
/// number, which goes up with the generations and has a range for each chip;
/// by its name only where the number is in no range known here.
fn rtx_40_or_50(device: u32, name: &str) -> bool {
    match device {
        // Everything before Ada (the RTX 30 ends at 0x25FF).
        0..=0x267F => false,
        // AD102 to AD107.
        0x2680..=0x28FF => true,
        // GB202, GB203, GB206 and GB207; GB205.
        0x2B80..=0x2DFF | 0x2F00..=0x2F7F => true,
        _ => named_40_or_50(name),
    }
}

/// [`rtx_40_or_50`] by the name: "GeForce RTX 4070 Laptop GPU", "RTX 5000 Ada
/// Generation", "RTX PRO 6000 Blackwell"; not "Quadro RTX 4000", which is
/// older and has the number alone.
fn named_40_or_50(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| matches!(*w, "ADA" | "BLACKWELL")) {
        return true;
    }
    let numbered = |w: &str| w.len() == 4 && (w.starts_with("40") || w.starts_with("50")) && w.bytes().all(|b| b.is_ascii_digit());
    words.contains(&"GEFORCE") && words.windows(2).any(|w| w[0] == "RTX" && numbered(w[1]))
}

/// The file of NVIDIA's Ray Reconstruction, beside that of DLSS.
pub const RECONSTRUCTION_FILE: &str = "nvngx_dlssd.dll";

/// The least memory of its own a card has for Max Ray Tracing: 11 GiB, which
/// the cards sold as 12 GB have.
pub const MAX_RAY_TRACING_MEMORY: u64 = 11 << 30;

/// What a PC lacks for Max Ray Tracing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    /// An NVIDIA card of the RTX family (or the card is not known).
    Card,
    /// [`MAX_RAY_TRACING_MEMORY`].
    Memory,
    /// [`RECONSTRUCTION_FILE`].
    File,
}

impl Lack {
    /// The message key of the reason, for both menus.
    pub const fn key(self) -> &'static str {
        match self {
            Lack::Card => "look.max_rt.no_card",
            Lack::Memory => "look.max_rt.no_memory",
            Lack::File => "look.max_rt.no_file",
        }
    }

    /// The reason in the log.
    pub const fn word(self) -> &'static str {
        match self {
            Lack::Card => "no_nvidia_rtx_card",
            Lack::Memory => "card_memory_under_11_gib",
            Lack::File => "nvngx_dlssd_dll_missing",
        }
    }
}

/// What is missing for Max Ray Tracing on the card of `vendor`, `name` and
/// `memory` bytes of its own, as DXGI describes it; `file`: whether
/// [`RECONSTRUCTION_FILE`] is there.
pub fn max_ray_tracing_lacks(vendor: u32, name: &str, memory: u64, file: bool) -> Option<Lack> {
    let rtx = name.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.eq_ignore_ascii_case("RTX"));
    if vendor != NVIDIA || !rtx {
        Some(Lack::Card)
    } else if memory < MAX_RAY_TRACING_MEMORY {
        Some(Lack::Memory)
    } else if !file {
        Some(Lack::File)
    } else {
        None
    }
}

/// Whether Max Ray Tracing runs where the player chose nothing: on a PC that
/// lacks nothing for it, with the consoles that have the title's better
/// picture (the Series X and the PS5 Pro, not the Series S).
pub const fn max_ray_tracing_by_default(series_s: bool, lacks: Option<Lack>) -> bool {
    !series_s && lacks.is_none()
}

/// An NVIDIA RTX card's family, as DLSS 5 divides them. (The rule by name below is adapted,
/// GPL-3.0-or-later: `work/ORIGINS.md`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtxFamily {
    /// RTX 20, 30 and 40.
    Legacy,
    /// RTX 50.
    Blackwell,
}

/// Workstation numbers overlap across architectures, so the full family branding is required.
fn workstation_card(model: &[&str]) -> Option<RtxFamily> {
    match model {
        ["PRO", "6000", "BLACKWELL", "WORKSTATION", "EDITION"]
        | [
            "PRO",
            "6000",
            "BLACKWELL",
            "MAX-Q",
            "WORKSTATION",
            "EDITION",
        ]
        | ["PRO", "4000", "BLACKWELL", "SFF", "EDITION"] => return Some(RtxFamily::Blackwell),
        _ => {}
    }
    let model = match model {
        [base @ .., "LAPTOP" | "MOBILE", "GPU"] | [base @ .., "LAPTOP" | "MOBILE"] => base,
        _ => model,
    };
    match model {
        [
            "A400" | "A500" | "A1000" | "A2000" | "A3000" | "A4000" | "A4500" | "A5000" | "A5500"
            | "A6000",
        ]
        | ["A1000", "6GB"]
        | ["A2000", "8GB" | "12GB"]
        | ["A3000", "12GB"] => Some(RtxFamily::Legacy),
        [
            "2000" | "3000" | "3500" | "4000" | "5000" | "6000",
            "ADA",
            tail @ ..,
        ]
        | ["4000", "SFF", "ADA", tail @ ..]
            if matches!(tail, [] | ["GENERATION"]) =>
        {
            Some(RtxFamily::Legacy)
        }
        [
            "PRO",
            "500" | "1000" | "2000" | "3000" | "4000" | "4500" | "5000" | "6000",
            "BLACKWELL",
            tail @ ..,
        ] if matches!(tail, [] | ["GENERATION"]) => Some(RtxFamily::Blackwell),
        _ => None,
    }
}

/// The family of a card by its name, as DXGI describes it; none for a card that is no RTX, or
/// whose name says it in no way known here.
pub fn rtx_family(vendor: u32, name: &str) -> Option<RtxFamily> {
    if vendor != NVIDIA {
        return None;
    }
    let name = name.to_ascii_uppercase();
    let mut parts = name.trim_end_matches('\0').split_ascii_whitespace();
    let mut workstation = parts.clone();
    let first = workstation.next()?;
    if first == "RTX" || (first == "NVIDIA" && workstation.next() == Some("RTX")) {
        return workstation_card(&workstation.collect::<Vec<_>>());
    }
    if !parts.any(|word| word == "GEFORCE") || parts.next() != Some("RTX") {
        return None;
    }
    let model = parts.next()?;
    let digits = model
        .strip_suffix("TI")
        .or_else(|| model.strip_suffix('D'))
        .unwrap_or(model);
    match digits.as_bytes() {
        [b'2'..=b'4', b'0', b'1'..=b'9', b'0'..=b'9'] => Some(RtxFamily::Legacy),
        [b'5', b'0', b'1'..=b'9', b'0'..=b'9'] => Some(RtxFamily::Blackwell),
        _ => None,
    }
}

/// The file of NVIDIA's DLSS 5 (neural rendering), beside that of DLSS. None comes with wooL.
pub const NEURAL_FILE: &str = "nvngx_dlssnr.dll";

/// [`rtx_family`], and the PRO 5000 cards whose name has their memory in it.
pub fn neural_family(vendor: u32, name: &str) -> Option<RtxFamily> {
    rtx_family(vendor, name).or_else(|| {
        let name = name.trim_end_matches('\0').to_ascii_uppercase();
        let mut parts: Vec<_> = name.split_ascii_whitespace().collect();
        let start = usize::from(parts.first() == Some(&"NVIDIA"));
        if !matches!(&parts[start..], ["RTX", "PRO", "5000", "48GB" | "72GB", "BLACKWELL", ..]) {
            return None;
        }
        parts.remove(start + 3);
        rtx_family(vendor, &parts.join(" "))
    })
}

/// What a PC lacks for neural rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeuralLack {
    /// A card NVIDIA offers it on: the RTX 50 (or the card is not known).
    Card,
    /// [`NEURAL_FILE`].
    File,
}

impl NeuralLack {
    /// The message key of the reason, for both menus.
    pub const fn key(self) -> &'static str {
        match self {
            NeuralLack::Card => "look.neural.no_card",
            NeuralLack::File => "look.neural.no_file",
        }
    }
}

/// What is missing for neural rendering on the card of `vendor` and `name`; `file`: whether
/// [`NEURAL_FILE`] is there. The card is said first.
pub fn neural_rendering_lacks(vendor: u32, name: &str, file: bool) -> Option<NeuralLack> {
    if neural_family(vendor, name) != Some(RtxFamily::Blackwell) {
        Some(NeuralLack::Card)
    } else if !file {
        Some(NeuralLack::File)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neural_rendering_is_for_the_rtx_50_with_nvidias_file() {
        for name in ["NVIDIA GeForce RTX 5090", "NVIDIA GeForce RTX 5070 Ti", "NVIDIA GeForce RTX 5060 Laptop GPU", "NVIDIA RTX PRO 5000 72GB Blackwell"] {
            assert_eq!(neural_rendering_lacks(NVIDIA, name, true), None, "{name}");
            assert_eq!(neural_rendering_lacks(NVIDIA, name, false), Some(NeuralLack::File), "{name}");
        }
        for (vendor, name) in [
            (NVIDIA, "NVIDIA GeForce RTX 4080 SUPER"),
            (NVIDIA, "NVIDIA RTX 5000 Ada Generation"),
            (NVIDIA, "Quadro RTX 5000"),
            (NVIDIA, ""),
            (0x1002, "NVIDIA GeForce RTX 5090"),
        ] {
            for file in [false, true] {
                assert_eq!(neural_rendering_lacks(vendor, name, file), Some(NeuralLack::Card), "{name}");
            }
        }
    }

    #[test]
    fn max_ray_tracing_is_on_by_itself_for_the_better_consoles_where_it_can_run() {
        assert!(max_ray_tracing_by_default(false, None));
        assert!(!max_ray_tracing_by_default(true, None));
        for lack in [Lack::Card, Lack::Memory, Lack::File] {
            assert!(!max_ray_tracing_by_default(false, Some(lack)) && !max_ray_tracing_by_default(true, Some(lack)));
        }
    }

    #[test]
    fn max_ray_tracing_is_for_rtx_cards_of_the_12_gb_class_with_the_file() {
        const GIB: u64 = 1 << 30;
        let mib = |n: u64| n << 20;
        for (name, memory) in [
            ("NVIDIA GeForce RTX 5070 Ti", mib(15_907)),
            ("NVIDIA GeForce RTX 3060", mib(12_110)),
            ("NVIDIA GeForce RTX 4070", mib(11_994)),
            ("NVIDIA TITAN RTX", 24 * GIB),
            ("NVIDIA RTX A4000", 16 * GIB),
            ("NVIDIA GeForce RTX 4090", 11 * GIB),
        ] {
            assert_eq!(max_ray_tracing_lacks(NVIDIA, name, memory, true), None, "{name}");
            assert_eq!(max_ray_tracing_lacks(NVIDIA, name, memory, false), Some(Lack::File), "{name}");
        }
        for (vendor, name, memory, lack) in [
            (NVIDIA, "NVIDIA GeForce RTX 3080", mib(10_053), Lack::Memory),
            (NVIDIA, "NVIDIA GeForce RTX 4060", 8 * GIB, Lack::Memory),
            (NVIDIA, "NVIDIA GeForce RTX 4090", 11 * GIB - 1, Lack::Memory),
            // Memory that is not known is too little.
            (NVIDIA, "NVIDIA GeForce RTX 4090", 0, Lack::Memory),
            (NVIDIA, "NVIDIA TITAN Xp", 12 * GIB, Lack::Card),
            (NVIDIA, "NVIDIA GeForce GTX 1080 Ti", 11 * GIB, Lack::Card),
            (NVIDIA, "", 16 * GIB, Lack::Card),
            (0x1002, "AMD Radeon RX 9070 XT", 16 * GIB, Lack::Card),
            (0x8086, "Intel(R) Arc(TM) A770 Graphics", 16 * GIB, Lack::Card),
            (0, "RTX", 16 * GIB, Lack::Card),
        ] {
            assert_eq!(max_ray_tracing_lacks(vendor, name, memory, true), Some(lack), "{name}");
        }
    }

    #[test]
    fn the_rtx_40_and_50_get_m_by_their_number() {
        for (device, name) in [
            (0x2684, "NVIDIA GeForce RTX 4090"),
            (0x2704, "NVIDIA GeForce RTX 4080"),
            (0x2786, "NVIDIA GeForce RTX 4070"),
            (0x2882, "NVIDIA GeForce RTX 4060"),
            (0x28A1, "NVIDIA GeForce RTX 4050 Laptop GPU"),
            (0x2757, "NVIDIA GeForce RTX 4090 Laptop GPU"),
            (0x26B1, "NVIDIA RTX 6000 Ada Generation"),
            (0x27B0, "NVIDIA RTX 4000 SFF Ada Generation"),
            (0x2B85, "NVIDIA GeForce RTX 5090"),
            (0x2C02, "NVIDIA GeForce RTX 5080"),
            (0x2C58, "NVIDIA GeForce RTX 5090 Laptop GPU"),
            (0x2F04, "NVIDIA GeForce RTX 5070"),
            (0x2D04, "NVIDIA GeForce RTX 5060 Ti"),
            (0x2BB1, "NVIDIA RTX PRO 6000 Blackwell Workstation Edition"),
        ] {
            assert_eq!(default_dlss_preset(NVIDIA, device, name), "M", "{name}");
            // The number alone tells.
            assert_eq!(default_dlss_preset(NVIDIA, device, ""), "M", "{device:#x}");
        }
    }

    #[test]
    fn the_older_ones_and_other_makers_get_k() {
        for (device, name) in [
            (0x2204, "NVIDIA GeForce RTX 3090"),
            (0x25A2, "NVIDIA GeForce RTX 3050 Laptop GPU"),
            (0x24B0, "NVIDIA RTX A5000"),
            (0x1E84, "NVIDIA GeForce RTX 2070 SUPER"),
            (0x1EB1, "Quadro RTX 4000"),
            (0x1EB0, "Quadro RTX 5000"),
        ] {
            assert_eq!(default_dlss_preset(NVIDIA, device, name), "K", "{name}");
        }
        assert_eq!(default_dlss_preset(0x1002, 0x7550, "AMD Radeon RX 9070 XT"), "K");
        assert_eq!(default_dlss_preset(0x8086, 0xE20B, "Intel(R) Arc(TM) B580 Graphics"), "K");
        assert_eq!(default_dlss_preset(0, 0, ""), "K");
    }

    /// A number of no range known: the name, and K where it says nothing.
    #[test]
    fn an_unknown_number_goes_by_the_name() {
        for name in ["NVIDIA GeForce RTX 5050", "NVIDIA GeForce RTX 4070 Ti SUPER", "NVIDIA RTX 2000 Ada Generation", "NVIDIA RTX PRO 4000 Blackwell"] {
            assert_eq!(default_dlss_preset(NVIDIA, 0x3500, name), "M", "{name}");
        }
        for name in ["", "NVIDIA GeForce RTX 6090", "Quadro RTX 5000", "NVIDIA RTX A4000", "NVIDIA Graphics Device"] {
            assert_eq!(default_dlss_preset(NVIDIA, 0x3500, name), "K", "{name}");
        }
    }
}
