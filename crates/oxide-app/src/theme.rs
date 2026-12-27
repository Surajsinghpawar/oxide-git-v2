/// Calm, soft, Zed / rustyfiles-inspired design tokens.
/// Strict 4/8px spacing scale, soft 1px borders, ONE accent color per theme.

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
#[allow(dead_code)]
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;

pub const R_SM: f32 = 4.0;
pub const R_MD: f32 = 6.0;
pub const R_LG: f32 = 10.0;
#[allow(dead_code)]
pub const R_XL: f32 = 12.0;

pub const FONT_XS: f32 = 11.0;
pub const FONT_SM: f32 = 12.0;
pub const FONT_MD: f32 = 13.0;
pub const FONT_LG: f32 = 15.0;

/// Soft, harmonious colors for commit graph lanes & author avatars.
pub const LANE_COLORS_DARK: [u32; 8] = [
    0x5c9cf5, // blue
    0x4cc38a, // emerald
    0xc59bf5, // violet
    0xdfb15b, // amber
    0xe86b6b, // coral
    0x4ec9d4, // cyan
    0xe692c8, // rose
    0x9cc75a, // lime
];

pub const LANE_COLORS_LIGHT: [u32; 8] = [
    0x2b6fe8, // blue
    0x1f854d, // emerald
    0x7c3aed, // violet
    0xb45309, // amber
    0xc93b3b, // coral
    0x0e7490, // cyan
    0xbe185d, // rose
    0x4d7c0f, // lime
];

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    // Surfaces
    pub bg_canvas: u32,
    pub bg_panel: u32,
    pub bg_elevated: u32,
    pub bg_input: u32,
    pub bg_hover: u32,
    pub bg_selected: u32,
    pub bg_overlay: u32,
    // Soft 1px borders
    pub border: u32,
    pub border_subtle: u32,
    // Typography
    pub text_pri: u32,
    pub text_sec: u32,
    pub text_muted: u32,
    // Single calm accent color
    pub accent: u32,
    pub accent_bg: u32,
    pub accent_hover: u32,
    // Semantic Git / Diff colors
    pub add_fg: u32,
    pub add_bg: u32,
    pub add_word_bg: u32,
    pub del_fg: u32,
    pub del_bg: u32,
    pub del_word_bg: u32,
    pub mod_fg: u32,
    pub mod_bg: u32,
    pub hunk_bg: u32,
    // Syntax tokens
    pub syn_kw: u32,
    pub syn_str: u32,
    pub syn_cmt: u32,
    pub syn_num: u32,
    pub syn_type: u32,
    // Semantic overlay, contrast & window chrome tokens
    pub text_on_accent: u32,
    pub text_on_warn: u32,
    pub scrim_modal: u32,
    pub scrim_palette: u32,
    pub win_close_hover: u32,
    pub win_close_active: u32,
    pub diff_filler_bg: u32,
}

/// Transparent RGBA token for clearing backgrounds/borders without raw hex literals at call sites.
pub const TRANSPARENT: u32 = 0x00000000;

/// Converts a base-16px design value into GPUI `Rems` so it scales with `window.set_rem_size(...)`.
#[inline]
pub const fn r(base_px: f32) -> gpui::Rems {
    gpui::Rems(base_px / 16.0)
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_canvas: 0x0f1216,
            bg_panel: 0x151920,
            bg_elevated: 0x1c212a,
            bg_input: 0x0e1116,
            bg_hover: 0x222833,
            bg_selected: 0x1d2c42,
            bg_overlay: 0x181d25,
            border: 0x2c3340,
            border_subtle: 0x212731,
            text_pri: 0xe6eaf0,
            text_sec: 0xa3adbc,
            text_muted: 0x6e7888,
            // One calm Zed-like blue accent
            accent: 0x5c9cf5,
            accent_bg: 0x1a2c47,
            accent_hover: 0x70aaf8,
            // Soft semantic diff / status tints
            add_fg: 0x4cc38a,
            add_bg: 0x13261d,
            add_word_bg: 0x1f4733,
            del_fg: 0xe86b6b,
            del_bg: 0x2c1719,
            del_word_bg: 0x522528,
            mod_fg: 0xdfb15b,
            mod_bg: 0x2a2315,
            hunk_bg: 0x18212f,
            // Soft syntax palette
            syn_kw: 0xc59bf5,
            syn_str: 0x7fd19f,
            syn_cmt: 0x6a7382,
            syn_num: 0xe6a870,
            syn_type: 0x78b7f5,
            text_on_accent: 0xffffff,
            text_on_warn: 0x111111,
            scrim_modal: 0x090b0eb0,
            scrim_palette: 0x090b0e90,
            win_close_hover: 0xe81123,
            win_close_active: 0xc50f1f,
            diff_filler_bg: 0xffffff0a,
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg_canvas: 0xfbfcfd,
            bg_panel: 0xf4f6f8,
            bg_elevated: 0xffffff,
            bg_input: 0xffffff,
            bg_hover: 0xeaeef3,
            bg_selected: 0xe5effc,
            bg_overlay: 0xffffff,
            border: 0xd8dee6,
            border_subtle: 0xe6ebf0,
            text_pri: 0x1d232b,
            text_sec: 0x525d6b,
            text_muted: 0x7b8594,
            // Same single calm blue accent family
            accent: 0x2b6fe8,
            accent_bg: 0xe6eefd,
            accent_hover: 0x1d5ed4,
            // Soft semantic diff / status tints
            add_fg: 0x1f854d,
            add_bg: 0xeaf8ef,
            add_word_bg: 0xc4ecd2,
            del_fg: 0xc93b3b,
            del_bg: 0xfdeeee,
            del_word_bg: 0xf7cccc,
            mod_fg: 0xa16b08,
            mod_bg: 0xfdf5e2,
            hunk_bg: 0xedf2fa,
            // Soft syntax palette
            syn_kw: 0x7c3aed,
            syn_str: 0x18794e,
            syn_cmt: 0x86909e,
            syn_num: 0xb45309,
            syn_type: 0x1d4ed8,
            text_on_accent: 0xffffff,
            text_on_warn: 0x111111,
            scrim_modal: 0x090b0eb0,
            scrim_palette: 0x090b0e90,
            win_close_hover: 0xe81123,
            win_close_active: 0xc50f1f,
            diff_filler_bg: 0x0000000a,
        }
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    pub fn from_config(dark: bool, high_contrast: bool) -> Self {
        let mut p = Self::from_dark(dark);
        if high_contrast {
            if dark {
                p.border = 0x5c6b82;
                p.border_subtle = 0x3f4b5e;
                p.text_pri = 0xffffff;
                p.text_sec = 0xd2d9e4;
                p.text_muted = 0x9aa5b5;
            } else {
                p.border = 0x6b7788;
                p.border_subtle = 0x9aa5b5;
                p.text_pri = 0x0b0e13;
                p.text_sec = 0x262f3c;
                p.text_muted = 0x4b5563;
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::Palette;

    #[test]
    fn high_contrast_palette_increases_contrast() {
        let std_dark = Palette::from_config(true, false);
        let hc_dark = Palette::from_config(true, true);
        assert_ne!(std_dark.border, hc_dark.border);
        assert_eq!(hc_dark.text_pri, 0xffffff);

        let std_light = Palette::from_config(false, false);
        let hc_light = Palette::from_config(false, true);
        assert_ne!(std_light.border, hc_light.border);
        assert_eq!(hc_light.text_pri, 0x0b0e13);
    }
}
