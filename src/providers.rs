//! Central provider registry: display names, dashboard URLs, accent colors,
//! and curated core + popular providers.

#[derive(Debug, Clone, Copy)]
pub struct ProviderMeta {
    pub id: &'static str,
    pub display_name: &'static str,
    pub dashboard_url: &'static str,
    pub accent_rgb: (f64, f64, f64),
    pub core: bool,
}

pub const CURATED_PROVIDERS: &[ProviderMeta] = &[
    ProviderMeta {
        id: "antigravity",
        display_name: "Antigravity",
        dashboard_url: "https://antigravity.google/",
        accent_rgb: (0.42, 0.80, 0.52),
        core: true,
    },
    ProviderMeta {
        id: "zai",
        display_name: "z.ai / GLM",
        dashboard_url: "https://z.ai/manage-apikey/coding-plan/personal/my-plan",
        accent_rgb: (0.88, 0.36, 0.44),
        core: true,
    },
    ProviderMeta {
        id: "claude",
        display_name: "Claude",
        dashboard_url: "https://claude.ai/settings/usage",
        accent_rgb: (0.85, 0.52, 0.34),
        core: true,
    },
    ProviderMeta {
        id: "gemini",
        display_name: "Gemini",
        dashboard_url: "https://aistudio.google.com/",
        accent_rgb: (0.32, 0.56, 0.92),
        core: true,
    },
    ProviderMeta {
        id: "codex",
        display_name: "OpenAI Codex",
        dashboard_url: "https://chatgpt.com/codex/settings/usage",
        accent_rgb: (0.30, 0.72, 0.62),
        core: false,
    },
    ProviderMeta {
        id: "cursor",
        display_name: "Cursor",
        dashboard_url: "https://www.cursor.com/settings",
        accent_rgb: (0.58, 0.48, 0.90),
        core: false,
    },
    ProviderMeta {
        id: "copilot",
        display_name: "GitHub Copilot",
        dashboard_url: "https://github.com/settings/copilot",
        accent_rgb: (0.45, 0.62, 0.88),
        core: false,
    },
    ProviderMeta {
        id: "openrouter",
        display_name: "OpenRouter",
        dashboard_url: "https://openrouter.ai/activity",
        accent_rgb: (0.66, 0.50, 0.86),
        core: false,
    },
    ProviderMeta {
        id: "deepseek",
        display_name: "DeepSeek",
        dashboard_url: "https://platform.deepseek.com/usage",
        accent_rgb: (0.34, 0.54, 0.90),
        core: false,
    },
];

pub fn meta(id: &str) -> Option<&'static ProviderMeta> {
    CURATED_PROVIDERS.iter().find(|p| p.id == id)
}

pub fn display_name(id: &str) -> String {
    if let Some(m) = meta(id) {
        return m.display_name.to_string();
    }
    let mut c = id.to_string();
    if let Some(first) = c.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    c
}

pub fn dashboard_url(id: &str) -> Option<&'static str> {
    meta(id).map(|m| m.dashboard_url)
}

pub fn accent_rgb(id: &str) -> (f64, f64, f64) {
    meta(id)
        .map(|m| m.accent_rgb)
        .unwrap_or((0.22, 0.47, 0.85))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_covers_core_and_popular() {
        assert_eq!(CURATED_PROVIDERS.len(), 9);
        assert_eq!(display_name("zai"), "z.ai / GLM");
        assert_eq!(display_name("codex"), "OpenAI Codex");
        assert_eq!(display_name("custom"), "Custom");
        assert!(dashboard_url("zai").is_some());
        assert!(dashboard_url("unknown").is_none());
    }
}
