//! The shared colour palette — the one place a shell's colours are defined.
//!
//! A [`Palette`] carries a hex string per semantic role; the reader, chrome and
//! the study-panel's [`crate::panel::Color`] roles all resolve through it. A
//! shell fetches it as JSON (`plumbline_theme_palette_json`). Shells own
//! translucency: a search band, a Strong's underline, a weave connector are all
//! alpha over `gold` / `pin`, so they follow the theme for free.
//!
//! Every role painted as *text* must clear WCAG AA (4.5:1) against every surface
//! text is painted *on*, in every theme — enforced by
//! `contrast::every_text_role_clears_aa_on_every_surface`, which is why the
//! light muted tones are deeper than they look like they should be.

use serde::{Deserialize, Serialize};

/// A concrete, resolved theme (what actually paints).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Night,
    /// Named presets, inspired by well-known editor themes and tuned to clear
    /// the same WCAG-AA bar the built-ins do. Dark unless noted. (`parse` still
    /// accepts the retired `darcula` token, aliased to One Dark.) Everforest,
    /// Everforest Light, Gruvbox Light, Rosé Pine Dawn and Kanagawa were added
    /// 2026-12-09; their variants sit after Synthwave.
    SolarizedLight,
    SolarizedDark,
    Gruvbox,
    Nord,
    NordLight,
    OneDark,
    Sepia,
    CatppuccinMocha,
    CatppuccinLatte,
    TokyoNight,
    RosePine,
    Synthwave,
    Everforest,
    EverforestLight,
    GruvboxLight,
    RosePineDawn,
    Kanagawa,
    /// The house originals. Scriptorium is a medieval manuscript (light);
    /// Blueprint a cyanotype; Phosphor a green CRT with amber accents;
    /// HighContrast the deliberate low-vision option (light).
    Scriptorium,
    Blueprint,
    Phosphor,
    HighContrast,
}

impl Theme {
    pub fn token(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Night => "night",
            Theme::SolarizedLight => "solarized-light",
            Theme::SolarizedDark => "solarized-dark",
            Theme::Gruvbox => "gruvbox",
            Theme::Nord => "nord",
            Theme::NordLight => "nord-light",
            Theme::OneDark => "one-dark",
            Theme::Sepia => "sepia",
            Theme::CatppuccinMocha => "catppuccin-mocha",
            Theme::CatppuccinLatte => "catppuccin-latte",
            Theme::TokyoNight => "tokyo-night",
            Theme::RosePine => "rose-pine",
            Theme::Synthwave => "synthwave",
            Theme::Everforest => "everforest",
            Theme::EverforestLight => "everforest-light",
            Theme::GruvboxLight => "gruvbox-light",
            Theme::RosePineDawn => "rose-pine-dawn",
            Theme::Kanagawa => "kanagawa",
            Theme::Scriptorium => "scriptorium",
            Theme::Blueprint => "blueprint",
            Theme::Phosphor => "phosphor",
            Theme::HighContrast => "high-contrast",
        }
    }
    pub fn parse(t: &str) -> Option<Theme> {
        match t {
            "light" => Some(Theme::Light),
            // Retired 2026-12-08: the warm brown dark. Nord is the dark theme.
            "dark" => Some(Theme::Nord),
            "night" => Some(Theme::Night),
            // Retired; a config that stored it lands on its nearest neighbour.
            "darcula" => Some(Theme::OneDark),
            "solarized-light" => Some(Theme::SolarizedLight),
            "solarized-dark" => Some(Theme::SolarizedDark),
            "gruvbox" => Some(Theme::Gruvbox),
            "nord" => Some(Theme::Nord),
            "nord-light" => Some(Theme::NordLight),
            "one-dark" => Some(Theme::OneDark),
            "sepia" => Some(Theme::Sepia),
            "catppuccin-mocha" => Some(Theme::CatppuccinMocha),
            "catppuccin-latte" => Some(Theme::CatppuccinLatte),
            "tokyo-night" => Some(Theme::TokyoNight),
            "rose-pine" => Some(Theme::RosePine),
            "synthwave" => Some(Theme::Synthwave),
            "everforest" => Some(Theme::Everforest),
            "everforest-light" => Some(Theme::EverforestLight),
            "gruvbox-light" => Some(Theme::GruvboxLight),
            "rose-pine-dawn" => Some(Theme::RosePineDawn),
            "kanagawa" => Some(Theme::Kanagawa),
            "scriptorium" => Some(Theme::Scriptorium),
            "blueprint" => Some(Theme::Blueprint),
            "phosphor" => Some(Theme::Phosphor),
            "high-contrast" => Some(Theme::HighContrast),
            _ => None,
        }
    }
    /// Whether the system chrome (scrollbars, dialogs) should be dark.
    pub fn is_dark(self) -> bool {
        !matches!(
            self,
            Theme::Light
                | Theme::NordLight
                | Theme::SolarizedLight
                | Theme::Sepia
                | Theme::CatppuccinLatte
                | Theme::EverforestLight
                | Theme::GruvboxLight
                | Theme::RosePineDawn
                | Theme::Scriptorium
                | Theme::HighContrast
        )
    }
}

/// What the *user* chose. `System` follows the OS light/dark preference; the
/// shell resolves it to a concrete [`Theme`] (choosing `Nord`, not `Night`, for
/// a dark system — night is an explicit opt-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Night,
    SolarizedLight,
    SolarizedDark,
    Gruvbox,
    Nord,
    NordLight,
    OneDark,
    Sepia,
    CatppuccinMocha,
    CatppuccinLatte,
    TokyoNight,
    RosePine,
    Synthwave,
    Everforest,
    EverforestLight,
    GruvboxLight,
    RosePineDawn,
    Kanagawa,
    Scriptorium,
    Blueprint,
    Phosphor,
    HighContrast,
}

impl ThemeChoice {
    pub fn token(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Night => "night",
            ThemeChoice::SolarizedLight => "solarized-light",
            ThemeChoice::SolarizedDark => "solarized-dark",
            ThemeChoice::Gruvbox => "gruvbox",
            ThemeChoice::Nord => "nord",
            ThemeChoice::NordLight => "nord-light",
            ThemeChoice::OneDark => "one-dark",
            ThemeChoice::Sepia => "sepia",
            ThemeChoice::CatppuccinMocha => "catppuccin-mocha",
            ThemeChoice::CatppuccinLatte => "catppuccin-latte",
            ThemeChoice::TokyoNight => "tokyo-night",
            ThemeChoice::RosePine => "rose-pine",
            ThemeChoice::Synthwave => "synthwave",
            ThemeChoice::Everforest => "everforest",
            ThemeChoice::EverforestLight => "everforest-light",
            ThemeChoice::GruvboxLight => "gruvbox-light",
            ThemeChoice::RosePineDawn => "rose-pine-dawn",
            ThemeChoice::Kanagawa => "kanagawa",
            ThemeChoice::Scriptorium => "scriptorium",
            ThemeChoice::Blueprint => "blueprint",
            ThemeChoice::Phosphor => "phosphor",
            ThemeChoice::HighContrast => "high-contrast",
        }
    }
    pub fn parse(t: &str) -> Option<ThemeChoice> {
        match t {
            "system" => Some(ThemeChoice::System),
            "light" => Some(ThemeChoice::Light),
            // Retired; see `Theme::parse`.
            "dark" => Some(ThemeChoice::Nord),
            "night" => Some(ThemeChoice::Night),
            // Retired; see `Theme::parse`.
            "darcula" => Some(ThemeChoice::OneDark),
            "solarized-light" => Some(ThemeChoice::SolarizedLight),
            "solarized-dark" => Some(ThemeChoice::SolarizedDark),
            "gruvbox" => Some(ThemeChoice::Gruvbox),
            "nord" => Some(ThemeChoice::Nord),
            "nord-light" => Some(ThemeChoice::NordLight),
            "one-dark" => Some(ThemeChoice::OneDark),
            "sepia" => Some(ThemeChoice::Sepia),
            "catppuccin-mocha" => Some(ThemeChoice::CatppuccinMocha),
            "catppuccin-latte" => Some(ThemeChoice::CatppuccinLatte),
            "tokyo-night" => Some(ThemeChoice::TokyoNight),
            "rose-pine" => Some(ThemeChoice::RosePine),
            "synthwave" => Some(ThemeChoice::Synthwave),
            "everforest" => Some(ThemeChoice::Everforest),
            "everforest-light" => Some(ThemeChoice::EverforestLight),
            "gruvbox-light" => Some(ThemeChoice::GruvboxLight),
            "rose-pine-dawn" => Some(ThemeChoice::RosePineDawn),
            "kanagawa" => Some(ThemeChoice::Kanagawa),
            "scriptorium" => Some(ThemeChoice::Scriptorium),
            "blueprint" => Some(ThemeChoice::Blueprint),
            "phosphor" => Some(ThemeChoice::Phosphor),
            "high-contrast" => Some(ThemeChoice::HighContrast),
            _ => None,
        }
    }
    /// Resolve to a concrete theme; `System` uses `system_dark`. The named
    /// presets are already concrete — they map straight through.
    pub fn resolve(self, system_dark: bool) -> Theme {
        match self {
            ThemeChoice::Light => Theme::Light,
            ThemeChoice::Night => Theme::Night,
            ThemeChoice::SolarizedLight => Theme::SolarizedLight,
            ThemeChoice::SolarizedDark => Theme::SolarizedDark,
            ThemeChoice::Gruvbox => Theme::Gruvbox,
            ThemeChoice::Nord => Theme::Nord,
            ThemeChoice::NordLight => Theme::NordLight,
            ThemeChoice::OneDark => Theme::OneDark,
            ThemeChoice::Sepia => Theme::Sepia,
            ThemeChoice::CatppuccinMocha => Theme::CatppuccinMocha,
            ThemeChoice::CatppuccinLatte => Theme::CatppuccinLatte,
            ThemeChoice::TokyoNight => Theme::TokyoNight,
            ThemeChoice::RosePine => Theme::RosePine,
            ThemeChoice::Synthwave => Theme::Synthwave,
            ThemeChoice::Everforest => Theme::Everforest,
            ThemeChoice::EverforestLight => Theme::EverforestLight,
            ThemeChoice::GruvboxLight => Theme::GruvboxLight,
            ThemeChoice::RosePineDawn => Theme::RosePineDawn,
            ThemeChoice::Kanagawa => Theme::Kanagawa,
            ThemeChoice::Scriptorium => Theme::Scriptorium,
            ThemeChoice::Blueprint => Theme::Blueprint,
            ThemeChoice::Phosphor => Theme::Phosphor,
            ThemeChoice::HighContrast => Theme::HighContrast,
            ThemeChoice::System => {
                if system_dark {
                    Theme::Nord
                } else {
                    Theme::NordLight
                }
            }
        }
    }
    /// The next choice when cycling the header toggle (Nord Light → Nord → night →
    /// system → light). The named presets are Settings-only and sit outside the
    /// cycle — cycling out of one returns to `System`.
    pub fn next(self) -> ThemeChoice {
        match self {
            ThemeChoice::NordLight => ThemeChoice::Nord,
            ThemeChoice::Nord => ThemeChoice::Night,
            ThemeChoice::Night => ThemeChoice::System,
            ThemeChoice::System => ThemeChoice::NordLight,
            _ => ThemeChoice::System,
        }
    }
    /// A short human label for the toggle button.
    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "Theme: system",
            ThemeChoice::Light => "Theme: light",
            ThemeChoice::Night => "Theme: night",
            ThemeChoice::SolarizedLight => "Theme: Solarized Light",
            ThemeChoice::SolarizedDark => "Theme: Solarized Dark",
            ThemeChoice::Gruvbox => "Theme: Gruvbox",
            ThemeChoice::Nord => "Theme: Nord",
            ThemeChoice::NordLight => "Theme: Nord Light",
            ThemeChoice::OneDark => "Theme: One Dark",
            ThemeChoice::Sepia => "Theme: Sepia",
            ThemeChoice::CatppuccinMocha => "Theme: Catppuccin Mocha",
            ThemeChoice::CatppuccinLatte => "Theme: Catppuccin Latte",
            ThemeChoice::TokyoNight => "Theme: Tokyo Night",
            ThemeChoice::RosePine => "Theme: Rosé Pine",
            ThemeChoice::Synthwave => "Theme: Synthwave",
            ThemeChoice::Everforest => "Theme: Everforest",
            ThemeChoice::EverforestLight => "Theme: Everforest Light",
            ThemeChoice::GruvboxLight => "Theme: Gruvbox Light",
            ThemeChoice::RosePineDawn => "Theme: Rosé Pine Dawn",
            ThemeChoice::Kanagawa => "Theme: Kanagawa",
            ThemeChoice::Scriptorium => "Theme: Scriptorium",
            ThemeChoice::Blueprint => "Theme: Blueprint",
            ThemeChoice::Phosphor => "Theme: Phosphor",
            ThemeChoice::HighContrast => "Theme: High Contrast",
        }
    }
}

/// Every themed colour, as a `#rrggbb` hex string. Serialized camelCase to the
/// shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    /// Whether this is a dark-ish theme (drives system-chrome choice).
    pub dark: bool,
    /// Reader canvas background (warm paper).
    pub paper: String,
    /// Primary body ink.
    pub ink: String,
    /// Muted secondary text (panel `Faded`).
    pub faded: String,
    /// Translator-supplied (italic) words in the reader.
    pub added: String,
    /// The divine name.
    pub divine: String,
    /// Psalm-superscription ink.
    pub title_ink: String,
    /// The gold accent (verse numbers, links, connectors, bands — via alpha).
    pub gold: String,
    /// A section header (spaced muted gold).
    pub section: String,
    /// Authority tiers.
    pub tier_god: String,
    pub tier_human: String,
    pub tier_machine: String,
    pub tier_research: String,
    /// Neutral grey (pronunciations, kind labels).
    pub mono: String,
    /// Morphology gloss tint.
    pub morph: String,
    /// A lemma shown small beside a chip.
    pub lemma: String,
    /// A horizontal rule / hairline.
    pub rule: String,
    /// Popup / study-panel paper.
    pub popup_paper: String,
    /// Pane-nav strip background.
    pub pane_nav_bg: String,
    /// The canon-overview strip background.
    pub strip_bg: String,
    /// Weave-authoring pin selection (blue base; drawn with alpha).
    pub pin: String,
    /// The reading map's three hues (see `crate::reading::Standing`), painting
    /// the navigator's book/chapter tiles. A shell owns the bloom: the glow is
    /// these same colours at rising alpha and spread.
    ///
    /// A chapter never read — gold, and glowing, so unopened scripture reads as
    /// treasure rather than as a gap in a checklist.
    pub read_unread: String,
    /// A chapter partway through — copper, clearly darker than the unread gold.
    pub read_partial: String,
    /// A chapter read all the way through — sage.
    pub read_done: String,
    /// The six colours a reading plan may wear (`plan::COLORS`, same order),
    /// each tuned to this theme: text-grade (WCAG AA) on every surface, so a
    /// plan's icon and chip read on paper, popup and nav strip alike. Six, not
    /// a wheel: a few that are guaranteed to sit well on this paper beat a
    /// picker that lets a reader choose one that does not.
    pub plan_rose: String,
    pub plan_amber: String,
    pub plan_moss: String,
    pub plan_teal: String,
    pub plan_sky: String,
    pub plan_violet: String,
}

impl Palette {
    /// A panel [`crate::panel::Color`] → this palette's hex, or `None` for
    /// `Ink` (the shell inherits the panel's themed body ink).
    pub fn panel_color(&self, c: crate::panel::Color) -> Option<&str> {
        use crate::panel::Color::*;
        Some(match c {
            Ink => return None,
            Faded => &self.faded,
            Gold => &self.gold,
            Section => &self.section,
            Mono => &self.mono,
            Lemma => &self.lemma,
        })
    }
}

/// The palette for a concrete theme.
pub fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Light => Palette {
            dark: false,
            paper: "#fcf9f4".into(),
            ink: "#211f1a".into(),
            faded: "#6c665d".into(),
            added: "#696661".into(),
            divine: "#4d3326".into(),
            title_ink: "#665c4d".into(),
            gold: "#7d632c".into(),
            section: "#776537".into(),
            tier_god: "#7d632c".into(),
            tier_human: "#556d51".into(),
            // #666666 is the lightest neutral grey clearing AA on `strip_bg`, so
            // both grey roles land there; the tier is told apart by position.
            tier_machine: "#666666".into(),
            tier_research: "#aa4838".into(),
            mono: "#666666".into(),
            morph: "#6a5a2a".into(),
            lemma: "#736544".into(),
            rule: "#d8cba8".into(),
            popup_paper: "#f2eee6".into(),
            pane_nav_bg: "#efeae1".into(),
            strip_bg: "#ebe6db".into(),
            pin: "#4073bf".into(),
            read_unread: "#c9a227".into(),
            read_partial: "#a8642c".into(),
            read_done: "#6f8f6a".into(),
            plan_rose: "#ba213a".into(),
            plan_amber: "#9e4512".into(),
            plan_moss: "#2a6d13".into(),
            plan_teal: "#136c65".into(),
            plan_sky: "#1f61ad".into(),
            plan_violet: "#8c26d5".into(),
        },
        // True-black night (OLED): pure-black paper, everything else tuned for it.
        Theme::Night => Palette {
            dark: true,
            paper: "#000000".into(),
            ink: "#d8d2c6".into(),
            faded: "#8a857a".into(),
            added: "#c8c1b0".into(), // see Dark — italics carry the distinction

            divine: "#d0ac86".into(),
            title_ink: "#a89e88".into(),
            gold: "#c9a24e".into(),
            section: "#b0925a".into(),
            tier_god: "#c9a24e".into(),
            tier_human: "#86ac82".into(),
            tier_machine: "#8f8f8f".into(),
            tier_research: "#cf6e5c".into(),
            mono: "#8f8f8f".into(),
            morph: "#a89a66".into(),
            lemma: "#b8a06f".into(),
            rule: "#33302a".into(),
            popup_paper: "#0d0d0b".into(),
            pane_nav_bg: "#0a0a08".into(),
            strip_bg: "#0a0a08".into(),
            pin: "#5f92cf".into(),
            read_unread: "#d8b23e".into(),
            read_partial: "#b87338".into(),
            read_done: "#86ac82".into(),
            plan_rose: "#d5576c".into(),
            plan_amber: "#d2601e".into(),
            plan_moss: "#409325".into(),
            plan_teal: "#249087".into(),
            plan_sky: "#4184d0".into(),
            plan_violet: "#a763d8".into(),
        },
        // ── named presets ─────────────────────────────────────────────────────
        // Muted roles are pushed lighter (dark themes) or darker (light) than
        // the originals, whose comment/base tones do not clear AA. The `read_*`
        // tiles reuse each theme's own gold/divine/tier_human so the navigator
        // belongs to the active theme rather than a fixed gold/copper/sage.
        //
        // Scriptorium: parchment and iron-gall ink, with the accent rubricated —
        // verse numbers, links and connectors in the scribe's red.
        // `tier_research` is plum so it cannot be read as the rubric.
        Theme::Scriptorium => Palette {
            dark: false,
            paper: "#f2e5c4".into(),
            ink: "#33261a".into(),
            faded: "#6a563d".into(),
            added: "#5d4d38".into(),
            divine: "#7c1a10".into(),
            title_ink: "#5a462e".into(),
            gold: "#96261b".into(),
            section: "#6b4c16".into(),
            tier_god: "#6d5115".into(),
            tier_human: "#49602a".into(),
            tier_machine: "#5c5442".into(),
            tier_research: "#6e3554".into(),
            mono: "#5c5442".into(),
            morph: "#5a4a20".into(),
            lemma: "#574f28".into(),
            rule: "#cdb98a".into(),
            popup_paper: "#ecdcb4".into(),
            pane_nav_bg: "#e9d6a9".into(),
            strip_bg: "#e4cf9e".into(),
            pin: "#1c5fa8".into(),
            read_unread: "#8a6414".into(),
            read_partial: "#96481b".into(),
            read_done: "#567244".into(),
            plan_rose: "#a11c33".into(),
            plan_amber: "#8a3c0f".into(),
            plan_moss: "#245f11".into(),
            plan_teal: "#105d57".into(),
            plan_sky: "#1a5394".into(),
            plan_violet: "#7921b8".into(),
        },
        // A cyanotype: Prussian-blue paper, pale chalk ink, drafting lines in
        // lighter blue. Gold stays for the divine name and the God tier.
        Theme::Blueprint => Palette {
            dark: true,
            paper: "#0e2a47".into(),
            ink: "#dbe9f7".into(),
            faded: "#96b5d6".into(),
            added: "#b3c9e2".into(),
            divine: "#f2c94c".into(),
            title_ink: "#a9c4e0".into(),
            gold: "#8fd0ff".into(),
            section: "#9cc3e8".into(),
            tier_god: "#f2c94c".into(),
            tier_human: "#8fd9a8".into(),
            tier_machine: "#a8bcd4".into(),
            tier_research: "#ff9d8a".into(),
            mono: "#a4b8cf".into(),
            morph: "#b7a4ef".into(),
            lemma: "#e0a9d0".into(),
            rule: "#29496e".into(),
            popup_paper: "#123253".into(),
            pane_nav_bg: "#143a5f".into(),
            strip_bg: "#17406a".into(),
            pin: "#ff8c42".into(),
            read_unread: "#f2c94c".into(),
            read_partial: "#ff9e64".into(),
            read_done: "#7fd0a0".into(),
            plan_rose: "#e79fab".into(),
            plan_amber: "#eba176".into(),
            plan_moss: "#58ca32".into(),
            plan_teal: "#31c6ba".into(),
            plan_sky: "#8fb6e3".into(),
            plan_violet: "#cba3e8".into(),
        },
        // A green-phosphor CRT with the amber second phosphor as the accent, so
        // links glow amber against green body text. Near-black paper with a
        // green cast — pure black is Night's.
        Theme::Phosphor => Palette {
            dark: true,
            paper: "#050a05".into(),
            ink: "#6fe58a".into(),
            faded: "#54ad6c".into(),
            added: "#8fdca4".into(),
            divine: "#e0b552".into(),
            title_ink: "#5fc07c".into(),
            gold: "#d99a2b".into(),
            section: "#7ac98f".into(),
            tier_god: "#d99a2b".into(),
            tier_human: "#6fe58a".into(),
            tier_machine: "#7fae8c".into(),
            tier_research: "#ff7e6e".into(),
            mono: "#74a882".into(),
            morph: "#8ad4a0".into(),
            lemma: "#a8d8b4".into(),
            rule: "#12331c".into(),
            popup_paper: "#081408".into(),
            pane_nav_bg: "#0a180c".into(),
            strip_bg: "#0c1c0e".into(),
            pin: "#38b6ff".into(),
            read_unread: "#d99a2b".into(),
            read_partial: "#ff8c42".into(),
            read_done: "#58c477".into(),
            plan_rose: "#d86376".into(),
            plan_amber: "#dd6520".into(),
            plan_moss: "#449b27".into(),
            plan_teal: "#26988e".into(),
            plan_sky: "#4e8cd3".into(),
            plan_violet: "#ad6ddb".into(),
        },
        // The low-vision option: pure white paper, pure black ink, every muted
        // role pulled far past AA — the quiet greys of the other light themes
        // are exactly what a low-vision reader cannot use.
        Theme::HighContrast => Palette {
            dark: false,
            paper: "#ffffff".into(),
            ink: "#000000".into(),
            faded: "#3d3d3d".into(),
            added: "#2e2e2e".into(),
            divine: "#3b2400".into(),
            title_ink: "#333333".into(),
            gold: "#6b4e00".into(),
            section: "#5c4a00".into(),
            tier_god: "#6b4e00".into(),
            tier_human: "#1d5c1d".into(),
            tier_machine: "#2e2e2e".into(),
            tier_research: "#8f1500".into(),
            mono: "#2e2e2e".into(),
            morph: "#4a3d00".into(),
            lemma: "#443b11".into(),
            rule: "#767676".into(),
            popup_paper: "#f5f5f5".into(),
            pane_nav_bg: "#ededed".into(),
            strip_bg: "#e5e5e5".into(),
            pin: "#0044cc".into(),
            read_unread: "#6b4e00".into(),
            read_partial: "#8f4700".into(),
            read_done: "#1d5c1d".into(),
            plan_rose: "#b8213a".into(),
            plan_amber: "#9e4512".into(),
            plan_moss: "#2a6d13".into(),
            plan_teal: "#136b64".into(),
            plan_sky: "#1e60ab".into(),
            plan_violet: "#8c25d4".into(),
        },
        Theme::SolarizedDark => Palette {
            dark: true,
            paper: "#002b36".into(),
            ink: "#cdd6d6".into(),
            faded: "#9fadad".into(),
            added: "#b9c6c6".into(),
            divine: "#e0a060".into(),
            title_ink: "#a9b7b7".into(),
            gold: "#d0ab4d".into(),
            section: "#c0a55a".into(),
            tier_god: "#d0ab4d".into(),
            tier_human: "#93c37a".into(),
            tier_machine: "#9fadad".into(),
            tier_research: "#f2857f".into(),
            mono: "#9fadad".into(),
            morph: "#bfae76".into(),
            lemma: "#c2b487".into(),
            rule: "#0e3b47".into(),
            popup_paper: "#073642".into(),
            pane_nav_bg: "#073642".into(),
            strip_bg: "#062f3a".into(),
            pin: "#268bd2".into(),
            read_unread: "#d0ab4d".into(),
            read_partial: "#e0a060".into(),
            read_done: "#93c37a".into(),
            plan_rose: "#e18796".into(),
            plan_amber: "#e78a54".into(),
            plan_moss: "#50b72e".into(),
            plan_teal: "#2db3a7".into(),
            plan_sky: "#74a5dc".into(),
            plan_violet: "#bf8de2".into(),
        },
        Theme::SolarizedLight => Palette {
            dark: false,
            paper: "#fdf6e3".into(),
            ink: "#3f4d52".into(),
            faded: "#465458".into(),
            added: "#4c5a56".into(),
            divine: "#6e3f22".into(),
            title_ink: "#4c5a50".into(),
            gold: "#6e5410".into(),
            section: "#66531f".into(),
            tier_god: "#6e5410".into(),
            tier_human: "#425720".into(),
            tier_machine: "#4c5654".into(),
            tier_research: "#9c2f1c".into(),
            mono: "#4c5654".into(),
            morph: "#544b22".into(),
            lemma: "#564f2b".into(),
            rule: "#d8d2bf".into(),
            popup_paper: "#eee8d5".into(),
            pane_nav_bg: "#eee8d5".into(),
            strip_bg: "#e8e1cd".into(),
            pin: "#1c6aa8".into(),
            read_unread: "#6e5410".into(),
            read_partial: "#6e3f22".into(),
            read_done: "#425720".into(),
            plan_rose: "#b42038".into(),
            plan_amber: "#9a4311".into(),
            plan_moss: "#296b13".into(),
            plan_teal: "#126861".into(),
            plan_sky: "#1d5ea7".into(),
            plan_violet: "#8825cf".into(),
        },
        Theme::Gruvbox => Palette {
            dark: true,
            paper: "#282828".into(),
            ink: "#ebdbb2".into(),
            faded: "#b0a189".into(),
            added: "#d5c9a5".into(),
            divine: "#fe8019".into(),
            title_ink: "#cabfa0".into(),
            gold: "#fabd2f".into(),
            section: "#d6a94a".into(),
            tier_god: "#fabd2f".into(),
            tier_human: "#b8bb26".into(),
            tier_machine: "#b0a99c".into(),
            tier_research: "#fb6a5a".into(),
            mono: "#b0a99c".into(),
            morph: "#d5be7a".into(),
            lemma: "#cdbf94".into(),
            rule: "#3c3836".into(),
            popup_paper: "#32302f".into(),
            pane_nav_bg: "#32302f".into(),
            strip_bg: "#1d2021".into(),
            pin: "#83a598".into(),
            read_unread: "#fabd2f".into(),
            read_partial: "#fe8019".into(),
            read_done: "#b8bb26".into(),
            plan_rose: "#e18695".into(),
            plan_amber: "#e68851".into(),
            plan_moss: "#4fb62d".into(),
            plan_teal: "#2db3a7".into(),
            plan_sky: "#72a4dc".into(),
            plan_violet: "#be8ce2".into(),
        },
        Theme::Nord => Palette {
            dark: true,
            paper: "#2e3440".into(),
            ink: "#eceff4".into(),
            faded: "#9aa5b8".into(),
            added: "#d8dee9".into(),
            divine: "#dc9a80".into(),
            title_ink: "#c2cad8".into(),
            gold: "#ebcb8b".into(),
            section: "#d0b978".into(),
            tier_god: "#ebcb8b".into(),
            tier_human: "#a3be8c".into(),
            tier_machine: "#aab4c4".into(),
            tier_research: "#e08a94".into(),
            mono: "#aab4c4".into(),
            morph: "#d6c48c".into(),
            lemma: "#cdbf9a".into(),
            rule: "#434c5e".into(),
            popup_paper: "#292e39".into(),
            pane_nav_bg: "#292e39".into(),
            strip_bg: "#272b34".into(),
            pin: "#81a1c1".into(),
            read_unread: "#ebcb8b".into(),
            read_partial: "#dc9a80".into(),
            read_done: "#a3be8c".into(),
            plan_rose: "#e28c9a".into(),
            plan_amber: "#e78e5a".into(),
            plan_moss: "#51ba2e".into(),
            plan_teal: "#2eb7ab".into(),
            plan_sky: "#79a8de".into(),
            plan_violet: "#c191e3".into(),
        },
        // Nord on its own Snow Storm ground (2026-12-08): what a light device
        // gets, as Nord is what a dark one gets. Polar Night for ink, the
        // Aurora hues darkened to clear AA on every surface.
        Theme::NordLight => Palette {
            dark: false,
            paper: "#eceff4".into(),
            ink: "#2e3440".into(),
            faded: "#4c566a".into(),
            added: "#505a6e".into(),
            divine: "#8f3d22".into(),
            title_ink: "#48526a".into(),
            gold: "#6b5210".into(),
            section: "#655216".into(),
            tier_god: "#6b5210".into(),
            tier_human: "#3b6327".into(),
            tier_machine: "#515b6e".into(),
            tier_research: "#a3303f".into(),
            mono: "#515b6e".into(),
            morph: "#665618".into(),
            lemma: "#5c5430".into(),
            rule: "#c8ced9".into(),
            popup_paper: "#e5e9f0".into(),
            pane_nav_bg: "#e1e6ee".into(),
            strip_bg: "#dde2eb".into(),
            pin: "#2f5f9e".into(),
            read_unread: "#6b5210".into(),
            read_partial: "#8f3d22".into(),
            read_done: "#3b6327".into(),
            plan_rose: "#a81d35".into(),
            plan_amber: "#8f3f10".into(),
            plan_moss: "#276412".into(),
            plan_teal: "#11615a".into(),
            plan_sky: "#1b579c".into(),
            plan_violet: "#7f22c2".into(),
        },
        // Atom / VS Code "One Dark": blue-grey ground, soft red/green/yellow/blue.
        Theme::OneDark => Palette {
            dark: true,
            paper: "#282c34".into(),
            ink: "#abb2bf".into(),
            faded: "#959cab".into(),
            added: "#c2c7d0".into(),
            divine: "#d19a66".into(),
            title_ink: "#9aa1ad".into(),
            gold: "#e5c07b".into(),
            section: "#cbab6e".into(),
            tier_god: "#e5c07b".into(),
            tier_human: "#98c379".into(),
            tier_machine: "#969eac".into(),
            tier_research: "#ef858d".into(),
            mono: "#969eac".into(),
            morph: "#cdb37a".into(),
            lemma: "#c3b892".into(),
            rule: "#3b4048".into(),
            popup_paper: "#21252b".into(),
            pane_nav_bg: "#2c313a".into(),
            strip_bg: "#21252b".into(),
            pin: "#61afef".into(),
            read_unread: "#e5c07b".into(),
            read_partial: "#d19a66".into(),
            read_done: "#98c379".into(),
            plan_rose: "#e18695".into(),
            plan_amber: "#e68953".into(),
            plan_moss: "#4fb62d".into(),
            plan_teal: "#2db3a7".into(),
            plan_sky: "#72a4dc".into(),
            plan_violet: "#be8ce2".into(),
        },
        // A warm-paper light theme for long reading.
        Theme::Sepia => Palette {
            dark: false,
            paper: "#f4ecd8".into(),
            ink: "#433422".into(),
            faded: "#6b5a44".into(),
            added: "#5c4e3c".into(),
            divine: "#7a3f1c".into(),
            title_ink: "#5a4a36".into(),
            gold: "#7a5c1e".into(),
            section: "#74601f".into(),
            tier_god: "#7a5c1e".into(),
            tier_human: "#4a6030".into(),
            tier_machine: "#5c554a".into(),
            tier_research: "#9c3a1e".into(),
            mono: "#5c554a".into(),
            morph: "#5a4a20".into(),
            lemma: "#574f2b".into(),
            rule: "#d8caa8".into(),
            popup_paper: "#efe6cf".into(),
            pane_nav_bg: "#ece2c9".into(),
            strip_bg: "#e8ddc2".into(),
            pin: "#1c6aa8".into(),
            read_unread: "#7a5c1e".into(),
            read_partial: "#7a3f1c".into(),
            read_done: "#4a6030".into(),
            plan_rose: "#b01f37".into(),
            plan_amber: "#974211".into(),
            plan_moss: "#286812".into(),
            plan_teal: "#12665f".into(),
            plan_sky: "#1d5ba3".into(),
            plan_violet: "#8424ca".into(),
        },
        // Catppuccin "Mocha": pastel dark — lavender ground, peach/yellow/green/pink.
        Theme::CatppuccinMocha => Palette {
            dark: true,
            paper: "#1e1e2e".into(),
            ink: "#cdd6f4".into(),
            faded: "#a6adc8".into(),
            added: "#bcc3e0".into(),
            divine: "#fab387".into(),
            title_ink: "#b8c0dc".into(),
            gold: "#f9e2af".into(),
            section: "#d9c48f".into(),
            tier_god: "#f9e2af".into(),
            tier_human: "#a6e3a1".into(),
            tier_machine: "#a0a6bf".into(),
            tier_research: "#f38ba8".into(),
            mono: "#a0a6bf".into(),
            morph: "#e0cf9a".into(),
            lemma: "#d0c9a8".into(),
            rule: "#45475a".into(),
            popup_paper: "#181825".into(),
            pane_nav_bg: "#26263a".into(),
            strip_bg: "#181825".into(),
            pin: "#89b4fa".into(),
            read_unread: "#f9e2af".into(),
            read_partial: "#fab387".into(),
            read_done: "#a6e3a1".into(),
            plan_rose: "#dd7889".into(),
            plan_amber: "#e37a3d".into(),
            plan_moss: "#4bab2b".into(),
            plan_teal: "#2aa79d".into(),
            plan_sky: "#639ad8".into(),
            plan_violet: "#b77fdf".into(),
        },
        // Catppuccin "Latte": the Mocha family on a bright ground, accents
        // darkened to clear AA on paper.
        Theme::CatppuccinLatte => Palette {
            dark: false,
            paper: "#eff1f5".into(),
            ink: "#4c4f69".into(),
            faded: "#5c5f77".into(),
            added: "#55586f".into(),
            divine: "#a03e08".into(),
            title_ink: "#565972".into(),
            gold: "#705515".into(),
            section: "#6a5518".into(),
            tier_god: "#705515".into(),
            tier_human: "#2f6a1c".into(),
            tier_machine: "#57596e".into(),
            tier_research: "#c20f36".into(),
            mono: "#57596e".into(),
            morph: "#6a5a20".into(),
            lemma: "#5f5730".into(),
            rule: "#ccd0da".into(),
            popup_paper: "#e6e9ef".into(),
            pane_nav_bg: "#dce0e8".into(),
            strip_bg: "#e6e9ef".into(),
            pin: "#1657cc".into(),
            read_unread: "#705515".into(),
            read_partial: "#a03e08".into(),
            read_done: "#2f6a1c".into(),
            plan_rose: "#b21f38".into(),
            plan_amber: "#994311".into(),
            plan_moss: "#296a13".into(),
            plan_teal: "#126760".into(),
            plan_sky: "#1d5da6".into(),
            plan_violet: "#8724ce".into(),
        },
        // "Tokyo Night": deep indigo ground, orange/yellow/green/blue accents.
        Theme::TokyoNight => Palette {
            dark: true,
            paper: "#1a1b26".into(),
            ink: "#c0caf5".into(),
            faded: "#8189b3".into(),
            added: "#aab2dd".into(),
            divine: "#ff9e64".into(),
            title_ink: "#a2abd4".into(),
            gold: "#e0af68".into(),
            section: "#c99f61".into(),
            tier_god: "#e0af68".into(),
            tier_human: "#9ece6a".into(),
            tier_machine: "#9aa0c4".into(),
            tier_research: "#f7768e".into(),
            mono: "#9aa0c4".into(),
            morph: "#cfa96a".into(),
            lemma: "#c4b48a".into(),
            rule: "#2a2e42".into(),
            popup_paper: "#16161e".into(),
            pane_nav_bg: "#20222e".into(),
            strip_bg: "#16161e".into(),
            pin: "#7aa2f7".into(),
            read_unread: "#e0af68".into(),
            read_partial: "#ff9e64".into(),
            read_done: "#9ece6a".into(),
            plan_rose: "#db7082".into(),
            plan_amber: "#e27232".into(),
            plan_moss: "#48a529".into(),
            plan_teal: "#29a298".into(),
            plan_sky: "#5b94d6".into(),
            plan_violet: "#b479de".into(),
        },
        // "Rosé Pine": muted rose/pine on a soft-black ground; `read_done`
        // borrows the foam cyan, clearly apart from the gold and rose.
        Theme::RosePine => Palette {
            dark: true,
            paper: "#191724".into(),
            ink: "#e0def4".into(),
            faded: "#a7a3c4".into(),
            added: "#cbc8e6".into(),
            divine: "#ebbcba".into(),
            title_ink: "#c8c4e0".into(),
            gold: "#f6c177".into(),
            section: "#d9a862".into(),
            tier_god: "#f6c177".into(),
            tier_human: "#9ccfd8".into(),
            tier_machine: "#a7a3c4".into(),
            tier_research: "#eb6f92".into(),
            mono: "#a7a3c4".into(),
            morph: "#e2c58a".into(),
            lemma: "#d4c49a".into(),
            rule: "#403d52".into(),
            popup_paper: "#1f1d2e".into(),
            pane_nav_bg: "#232135".into(),
            strip_bg: "#1f1d2e".into(),
            pin: "#c4a7e7".into(),
            read_unread: "#f6c177".into(),
            read_partial: "#ebbcba".into(),
            read_done: "#9ccfd8".into(),
            plan_rose: "#dc7183".into(),
            plan_amber: "#e27333".into(),
            plan_moss: "#49a62a".into(),
            plan_teal: "#29a298".into(),
            plan_sky: "#5c95d6".into(),
            plan_violet: "#b479de".into(),
        },
        // Synthwave: deep indigo-violet night sky, amber for the divine name.
        Theme::Synthwave => Palette {
            dark: true,
            paper: "#1a1033".into(),
            ink: "#f4ecff".into(),
            faded: "#b0a3dc".into(),
            added: "#d0a8e8".into(),
            divine: "#ffd75e".into(),
            title_ink: "#c4b4ee".into(),
            // Cyan, not the genre's hot pink: this role paints verse numbers,
            // every link, the connectors and the search band, and pink at that
            // volume reads as a highlighter over the text.
            gold: "#4fd6ff".into(),
            section: "#86c9ee".into(),
            tier_god: "#ffcf6b".into(),
            tier_human: "#66e2a8".into(),
            tier_machine: "#b4b0d8".into(),
            tier_research: "#ff7d92".into(),
            mono: "#b2aed2".into(),
            // Violet and pink, not blues: against a cyan accent, a blue gloss or
            // lemma reads as a link.
            morph: "#c49cff".into(),
            lemma: "#ff9fe0".into(),
            rule: "#45307a".into(),
            popup_paper: "#221443".into(),
            pane_nav_bg: "#271950".into(),
            strip_bg: "#2d1d5c".into(),
            // Magenta, same reason: a cyan band under cyan links is one signal
            // painted twice.
            pin: "#ff5fd2".into(),
            read_unread: "#ffc94d".into(),
            read_partial: "#ff9e64".into(),
            read_done: "#4ecca3".into(),
            plan_rose: "#de7a8b".into(),
            plan_amber: "#e47c40".into(),
            plan_moss: "#4bac2b".into(),
            plan_teal: "#2aa99f".into(),
            plan_sky: "#659bd8".into(),
            plan_violet: "#b881df".into(),
        },
        // "Everforest": a soft green-grey forest ground, warm cream ink.
        Theme::Everforest => Palette {
            dark: true,
            paper: "#2d353b".into(),
            ink: "#d3c6aa".into(),
            faded: "#a1ada4".into(),
            added: "#c5b99f".into(),
            divine: "#e69875".into(),
            title_ink: "#b9b39b".into(),
            gold: "#dbbc7f".into(),
            section: "#c4a86f".into(),
            tier_god: "#dbbc7f".into(),
            tier_human: "#a7c080".into(),
            tier_machine: "#a1ada4".into(),
            tier_research: "#ea9193".into(),
            mono: "#a1ada4".into(),
            morph: "#cbb682".into(),
            lemma: "#c0b592".into(),
            rule: "#475258".into(),
            popup_paper: "#343f44".into(),
            pane_nav_bg: "#343f44".into(),
            strip_bg: "#232a2e".into(),
            pin: "#7fbbb3".into(),
            read_unread: "#dbbc7f".into(),
            read_partial: "#e69875".into(),
            read_done: "#a7c080".into(),
            plan_rose: "#e594a1".into(),
            plan_amber: "#e99564".into(),
            plan_moss: "#55c031".into(),
            plan_teal: "#30bcb1".into(),
            plan_sky: "#81addf".into(),
            plan_violet: "#c598e6".into(),
        },
        // Everforest on its light ground; accents darkened to clear AA on paper.
        Theme::EverforestLight => Palette {
            dark: false,
            paper: "#fdf6e3".into(),
            ink: "#4f5b62".into(),
            faded: "#616b63".into(),
            added: "#5c6a72".into(),
            divine: "#aa4c0e".into(),
            title_ink: "#5f6b66".into(),
            gold: "#856200".into(),
            section: "#816316".into(),
            tier_god: "#856200".into(),
            tier_human: "#5d6b01".into(),
            tier_machine: "#616b63".into(),
            tier_research: "#c22f2d".into(),
            mono: "#616b63".into(),
            morph: "#776729".into(),
            lemma: "#6f6840".into(),
            rule: "#e0dcc7".into(),
            popup_paper: "#f4f0d9".into(),
            pane_nav_bg: "#efebd4".into(),
            strip_bg: "#f4f0d9".into(),
            pin: "#3a94c5".into(),
            read_unread: "#856200".into(),
            read_partial: "#aa4c0e".into(),
            read_done: "#5d6b01".into(),
            plan_rose: "#b21f38".into(),
            plan_amber: "#994311".into(),
            plan_moss: "#296a13".into(),
            plan_teal: "#126760".into(),
            plan_sky: "#1d5da6".into(),
            plan_violet: "#8724ce".into(),
        },
        // Gruvbox on its cream ground: the faded (dark) accents of the original.
        Theme::GruvboxLight => Palette {
            dark: false,
            paper: "#fbf1c7".into(),
            ink: "#3c3836".into(),
            faded: "#665c54".into(),
            added: "#504945".into(),
            divine: "#aa3803".into(),
            title_ink: "#5a514a".into(),
            gold: "#83550b".into(),
            section: "#7b581a".into(),
            tier_god: "#83550b".into(),
            tier_human: "#5f5b0a".into(),
            tier_machine: "#665c54".into(),
            tier_research: "#9d0006".into(),
            mono: "#665c54".into(),
            morph: "#715d1b".into(),
            lemma: "#6b5f36".into(),
            rule: "#d5c4a1".into(),
            popup_paper: "#f2e5bc".into(),
            pane_nav_bg: "#ebdbb2".into(),
            strip_bg: "#f2e5bc".into(),
            pin: "#076678".into(),
            read_unread: "#83550b".into(),
            read_partial: "#aa3803".into(),
            read_done: "#5f5b0a".into(),
            plan_rose: "#b21f38".into(),
            plan_amber: "#994311".into(),
            plan_moss: "#296a13".into(),
            plan_teal: "#126760".into(),
            plan_sky: "#1d5da6".into(),
            plan_violet: "#8724ce".into(),
        },
        // "Rosé Pine Dawn": the Rosé Pine family on warm off-white; `read_done` keeps the pine.
        Theme::RosePineDawn => Palette {
            dark: false,
            paper: "#faf4ed".into(),
            ink: "#575279".into(),
            faded: "#696580".into(),
            added: "#625d80".into(),
            divine: "#9c5064".into(),
            title_ink: "#67628a".into(),
            gold: "#8f5c10".into(),
            section: "#85601f".into(),
            tier_god: "#8f5c10".into(),
            tier_human: "#286983".into(),
            tier_machine: "#696580".into(),
            tier_research: "#a14d65".into(),
            mono: "#696580".into(),
            morph: "#7c6426".into(),
            lemma: "#72633c".into(),
            rule: "#dfdad9".into(),
            popup_paper: "#fffaf3".into(),
            pane_nav_bg: "#f2e9e1".into(),
            strip_bg: "#f2e9e1".into(),
            pin: "#907aa9".into(),
            read_unread: "#8f5c10".into(),
            read_partial: "#9c5064".into(),
            read_done: "#286983".into(),
            plan_rose: "#b21f38".into(),
            plan_amber: "#994311".into(),
            plan_moss: "#296a13".into(),
            plan_teal: "#126760".into(),
            plan_sky: "#1d5da6".into(),
            plan_violet: "#8724ce".into(),
        },
        // "Kanagawa": ink-wash night after Hokusai; carp yellow accent, wave blue for the pin.
        Theme::Kanagawa => Palette {
            dark: true,
            paper: "#1f1f28".into(),
            ink: "#dcd7ba".into(),
            faded: "#a6a69c".into(),
            added: "#c8c093".into(),
            divine: "#ffa066".into(),
            title_ink: "#c0bba4".into(),
            gold: "#e6c384".into(),
            section: "#c0a36e".into(),
            tier_god: "#e6c384".into(),
            tier_human: "#98bb6c".into(),
            tier_machine: "#a6a69c".into(),
            tier_research: "#e56e7c".into(),
            mono: "#a6a69c".into(),
            morph: "#d3bd86".into(),
            lemma: "#c7b88f".into(),
            rule: "#363646".into(),
            popup_paper: "#2a2a37".into(),
            pane_nav_bg: "#2a2a37".into(),
            strip_bg: "#16161d".into(),
            pin: "#7e9cd8".into(),
            read_unread: "#e6c384".into(),
            read_partial: "#ffa066".into(),
            read_done: "#98bb6c".into(),
            plan_rose: "#dd7385".into(),
            plan_amber: "#e37637".into(),
            plan_moss: "#4aa82b".into(),
            plan_teal: "#2aa49a".into(),
            plan_sky: "#6098d7".into(),
            plan_violet: "#b57bdf".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every concrete theme — one list shared by the roundtrip and contrast
    /// tests, so a theme added to `palette()` cannot skip either check.
    pub(super) const ALL_THEMES: [Theme; 23] = [
        Theme::Light,
        Theme::NordLight,
        Theme::Night,
        Theme::SolarizedLight,
        Theme::SolarizedDark,
        Theme::Gruvbox,
        Theme::Nord,
        Theme::OneDark,
        Theme::Sepia,
        Theme::CatppuccinMocha,
        Theme::CatppuccinLatte,
        Theme::TokyoNight,
        Theme::RosePine,
        Theme::Synthwave,
        Theme::Everforest,
        Theme::EverforestLight,
        Theme::GruvboxLight,
        Theme::RosePineDawn,
        Theme::Kanagawa,
        Theme::Scriptorium,
        Theme::Blueprint,
        Theme::Phosphor,
        Theme::HighContrast,
    ];

    #[test]
    fn theme_tokens_roundtrip() {
        for t in ALL_THEMES {
            assert_eq!(Theme::parse(t.token()), Some(t));
        }
        for c in [
            ThemeChoice::System,
            ThemeChoice::Light,
            ThemeChoice::Night,
            ThemeChoice::SolarizedLight,
            ThemeChoice::SolarizedDark,
            ThemeChoice::Gruvbox,
            ThemeChoice::Nord,
            ThemeChoice::OneDark,
            ThemeChoice::Sepia,
            ThemeChoice::CatppuccinMocha,
            ThemeChoice::CatppuccinLatte,
            ThemeChoice::TokyoNight,
            ThemeChoice::RosePine,
            ThemeChoice::Synthwave,
            ThemeChoice::Everforest,
            ThemeChoice::EverforestLight,
            ThemeChoice::GruvboxLight,
            ThemeChoice::RosePineDawn,
            ThemeChoice::Kanagawa,
            ThemeChoice::Scriptorium,
            ThemeChoice::Blueprint,
            ThemeChoice::Phosphor,
            ThemeChoice::HighContrast,
        ] {
            assert_eq!(ThemeChoice::parse(c.token()), Some(c));
        }
        assert_eq!(Theme::parse("nope"), None);
        // Retired but aliased, so a config that stored darcula opens on its
        // nearest neighbour instead of snapping to System.
        assert_eq!(Theme::parse("darcula"), Some(Theme::OneDark));
        assert_eq!(ThemeChoice::parse("darcula"), Some(ThemeChoice::OneDark));
    }

    #[test]
    fn system_resolves_and_cycle_visits_all() {
        assert_eq!(ThemeChoice::System.resolve(false), Theme::NordLight);
        assert_eq!(ThemeChoice::System.resolve(true), Theme::Nord);
        // The retired brown dark reads as Nord wherever it was stored.
        assert_eq!(ThemeChoice::parse("dark"), Some(ThemeChoice::Nord));
        assert_eq!(Theme::parse("dark"), Some(Theme::Nord));
        assert_eq!(ThemeChoice::Night.resolve(false), Theme::Night);
        // Cycling touches every choice.
        let mut seen = std::collections::HashSet::new();
        let mut c = ThemeChoice::NordLight;
        for _ in 0..4 {
            seen.insert(c.token());
            c = c.next();
        }
        assert_eq!(seen.len(), 4);
        assert_eq!(c, ThemeChoice::NordLight); // back to start
    }

    /// The light anchors that must not drift: paper and ink, the tier-God/gold
    /// identity the panel relies on, and the unread gold. Everything else is
    /// governed by the contrast test below, not by a pinned hex.
    #[test]
    fn light_anchors_hold() {
        let p = palette(Theme::Light);
        assert!(!p.dark);
        assert_eq!(p.paper, "#fcf9f4");
        assert_eq!(p.ink, "#211f1a");
        assert_eq!(p.tier_god, p.gold);
        assert_eq!(p.read_unread, "#c9a227");
    }

    #[test]
    fn panel_color_maps_and_ink_inherits() {
        let p = palette(Theme::Light);
        assert_eq!(p.panel_color(crate::panel::Color::Ink), None);
        assert_eq!(p.panel_color(crate::panel::Color::Gold), Some(p.gold.as_str()));
        assert_eq!(p.panel_color(crate::panel::Color::Mono), Some(p.mono.as_str()));
    }
}

/// The palette's accessibility floor, measured rather than eyeballed — the
/// guard that stops a palette tweak reintroducing an unreadable muted tone.
#[cfg(test)]
mod contrast {
    use super::*;

    /// WCAG AA for body text. Nothing in the palette is large-text-only (`faded`
    /// paints 11 px canon-strip labels, `mono` and `lemma` the panel's smallest
    /// type), so no role gets the 3:1 large-text threshold.
    const AA_BODY: f64 = 4.5;

    /// One sRGB channel → linear light (WCAG relative-luminance, step 1).
    fn linear(c: u8) -> f64 {
        let c = f64::from(c) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// `#rrggbb` → WCAG relative luminance.
    fn luminance(hex: &str) -> f64 {
        let h = hex.strip_prefix('#').unwrap_or_else(|| panic!("{hex} is not #rrggbb"));
        assert_eq!(h.len(), 6, "{hex} is not #rrggbb");
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or_else(|_| panic!("{hex} is not hex"));
        0.2126 * linear(byte(0)) + 0.7152 * linear(byte(2)) + 0.0722 * linear(byte(4))
    }

    /// The WCAG contrast ratio between two colours (order does not matter).
    fn ratio(a: &str, b: &str) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Every role a shell paints as text, paired with its wire name so a failure
    /// says which field to edit.
    fn text_roles(p: &Palette) -> Vec<(&'static str, &str)> {
        vec![
            ("ink", &p.ink),
            ("faded", &p.faded),
            ("added", &p.added),
            ("divine", &p.divine),
            ("titleInk", &p.title_ink),
            ("gold", &p.gold),
            ("section", &p.section),
            ("tierGod", &p.tier_god),
            ("tierHuman", &p.tier_human),
            ("tierMachine", &p.tier_machine),
            ("tierResearch", &p.tier_research),
            ("mono", &p.mono),
            ("morph", &p.morph),
            ("lemma", &p.lemma),
            // A reading plan's icon and chip accent — glyph-sized, but held to
            // body text's bar on purpose: a colour a reader picked must read.
            ("planRose", &p.plan_rose),
            ("planAmber", &p.plan_amber),
            ("planMoss", &p.plan_moss),
            ("planTeal", &p.plan_teal),
            ("planSky", &p.plan_sky),
            ("planViolet", &p.plan_violet),
        ]
    }

    /// Every surface a shell paints text on. Checked exhaustively rather than
    /// reasoning about which role lands where.
    fn surfaces(p: &Palette) -> Vec<(&'static str, &str)> {
        vec![
            ("paper", &p.paper),
            ("popupPaper", &p.popup_paper),
            ("paneNavBg", &p.pane_nav_bg),
            ("stripBg", &p.strip_bg),
        ]
    }

    /// Roles that carry no text, with the reason, so the exhaustiveness test
    /// below can prove nothing slipped past a contrast decision.
    const NOT_TEXT: &[(&str, &str)] = &[
        ("dark", "a flag, not a colour"),
        ("pin", "the weave-authoring selection band; shells draw it with alpha"),
        // 1.5:1 on paper, deliberately: a 3:1 hairline would turn every divider
        // into a hard line. Every control that draws it as a border carries its
        // own label — a text field, whose border is its only affordance, would not.
        ("rule", "a decorative hairline, never an only-affordance boundary"),
        // Composited at ≤0.30 alpha (fill) and ≤0.80 (border), so the raw hex
        // never reaches the screen; each tile also states its standing in a tooltip.
        ("readUnread", "reading-map tile paint, composited with alpha"),
        ("readPartial", "reading-map tile paint, composited with alpha"),
        ("readDone", "reading-map tile paint, composited with alpha"),
    ];

    #[test]
    fn every_text_role_clears_aa_on_every_surface() {
        for theme in super::tests::ALL_THEMES {
            let p = palette(theme);
            for (role, fg) in text_roles(&p) {
                for (surface, bg) in surfaces(&p) {
                    let r = ratio(fg, bg);
                    assert!(
                        r >= AA_BODY,
                        "{} theme: {role} {fg} on {surface} {bg} is {r:.2}:1 — \
                         WCAG AA body text needs {AA_BODY}:1",
                        theme.token(),
                    );
                }
            }
        }
    }

    /// A new palette field must declare itself: either it carries text (and the
    /// test above holds it to AA) or it says why it does not.
    #[test]
    fn no_role_escapes_the_contrast_decision() {
        let p = palette(Theme::Light);
        let json = serde_json::to_value(&p).expect("palette serializes");
        let keys = json.as_object().expect("palette is an object");
        let text: Vec<&str> = text_roles(&p).into_iter().map(|(n, _)| n).collect();
        let surf: Vec<&str> = surfaces(&p).into_iter().map(|(n, _)| n).collect();
        for key in keys.keys() {
            let k = key.as_str();
            let known = text.contains(&k) || surf.contains(&k) || NOT_TEXT.iter().any(|(n, _)| *n == k);
            assert!(
                known,
                "palette role `{k}` is new: add it to text_roles() — where it must \
                 clear WCAG AA on every surface — or to NOT_TEXT with the reason it \
                 carries no text"
            );
        }
        assert_eq!(
            keys.len(),
            text.len() + surf.len() + NOT_TEXT.len(),
            "a role is listed twice, or one was removed from Palette but not from these lists"
        );
    }

    /// The maths itself, against ratios the spec fixes — a broken `linear()`
    /// would otherwise pass everything above.
    #[test]
    fn ratio_matches_the_spec_extremes() {
        assert!((ratio("#000000", "#ffffff") - 21.0).abs() < 0.001);
        assert!((ratio("#ffffff", "#000000") - 21.0).abs() < 0.001);
        assert!((ratio("#777777", "#777777") - 1.0).abs() < 0.001);
        // The canonical AA-boundary grey: #767676 on white is 4.54:1.
        assert!((ratio("#767676", "#ffffff") - 4.54).abs() < 0.01);
    }
}
