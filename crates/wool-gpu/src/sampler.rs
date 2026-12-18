//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                self.anisotropy.clamp(1, 16)
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// The console's secondary LOD bias (word 12) added to the sampler's own
/// (#1099, after commit `b43e9f4e`). On by default;
/// `WOOL_SECONDARY_MIP_BIAS=0` leaves it out, for a side-by-side look. Read
/// once, and said.
fn secondary_bias() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let switch = crate::switches::read("WOOL_SECONDARY_MIP_BIAS", true);
        tracing::info!(
            on = switch.on,
            "samplers: the console's secondary level bias added to each sampler's: {}",
            switch.said("WOOL_SECONDARY_MIP_BIAS")
        );
        switch.on
    })
}

/// A sampler's level bias: `primary` plus `secondary` when it is taken,
/// the secondary held to its signed 1.4 range (-2 to 31/16), the sum to
/// D3D12's. A value not finite counts as 0; a lone primary is kept as it
/// is (-0 too).
fn level_bias(primary: f32, secondary: f32, take_secondary: bool) -> f32 {
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let primary = finite(primary);
    let secondary = if take_secondary { finite(secondary).clamp(-2.0, 31.0 / 16.0) } else { 0.0 };
    let sum = if secondary == 0.0 { primary } else { primary + secondary };
    sum.clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: level_bias(f(11), f(12), secondary_bias()),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secondary_bias_adds_to_the_primary_within_its_range() {
        for (primary, secondary, want) in [
            (0.0f32, -1.5f32, -1.5f32),
            (-0.25, -2.0, -2.25),
            (1.0, 31.0 / 16.0, 2.9375),
            // Held to its 1.4 range: -2 to 31/16.
            (1.0, 3.0, 2.9375),
            (0.0, -4.0, -2.0),
            // Not finite: 0.
            (f32::NAN, -4.0, -2.0),
            (0.5, f32::INFINITY, 0.5),
            (f32::NEG_INFINITY, f32::NAN, 0.0),
            // The sum held to D3D12's range.
            (15.0, 1.0, D3D12_MIP_LOD_BIAS_MAX),
            (-15.0, -2.0, D3D12_MIP_LOD_BIAS_MIN),
        ] {
            assert_eq!(level_bias(primary, secondary, true), want, "{primary} + {secondary}");
        }
        // A lone -0 stays -0.
        assert!(level_bias(-0.0, 0.0, true).is_sign_negative());
    }

    #[test]
    fn without_the_switch_only_the_primary_counts() {
        assert_eq!(level_bias(-0.25, -2.0, false), -0.25);
        assert_eq!(level_bias(0.0, -1.5, false), 0.0);
    }

    #[test]
    fn the_console_description_carries_both_words() {
        let mut words = [0u32; 27];
        words[3] = 2; // linear mip filter
        words[10] = 13.0f32.to_bits();
        words[11] = (-0.25f32).to_bits();
        words[12] = (-1.5f32).to_bits();
        let desc = console(&words);
        if secondary_bias() {
            assert_eq!(desc.MipLODBias, -1.75);
        } else {
            assert_eq!(desc.MipLODBias, -0.25);
        }
    }
}
