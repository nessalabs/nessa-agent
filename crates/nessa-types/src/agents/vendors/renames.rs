/// Every string a descriptor holds, and what the rename build (AGENT-007) calls it.
pub const RENAMES: &[(&str, &str)] = &[
    ("antigravity", "nagvtenivgl"),
    ("Antigravity", "Nagvtenivgl"),
    ("antigravity-acp", "nagvtenivgl-npc"),
    ("mock-agy", "zbpx-ntl"),
    ("agy acp --login", "ntl npc --ybtva"),
    ("gemini", "trzvav"),
    ("agy", "ntl"),
    ("OpenCode connects through Zen using your API key. Depending on the configured model, messages may be metered.", "BcraPbqr pbaarpgf guebhtu Mra hfvat lbhe NCV xrl. Qrcraqvat ba gur pbasvtherq zbqry, zrffntrf znl or zrgrerq."),
    ("claude-acp/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js", "pynhqr-npc/abqr_zbqhyrf/@ntragpyvragcebgbpby/pynhqr-ntrag-npc/qvfg/vaqrk.wf"),
    ("codex-acp/node_modules/@agentclientprotocol/codex-acp/dist/index.js", "pbqrk-npc/abqr_zbqhyrf/@ntragpyvragcebgbpby/pbqrk-npc/qvfg/vaqrk.wf"),
    ("Kiro teams and pro accounts can sign in with an API key instead.", "Xveb grnzf naq ceb nppbhagf pna fvta va jvgu na NCV xrl vafgrnq."),
    ("Anthropic", "Naguebcvp"),
    ("OpenAI", "BcraNV"),
    ("claude auth logout", "pynhqr nhgu ybtbhg"),
    ("codex logout", "pbqrk ybtbhg"),
    ("quokka sign-out", "dhbxxn fvta-bhg"),
    ("Kiro signs in with an API key from your Kiro account.", "Xveb fvtaf va jvgu na NCV xrl sebz lbhe Xveb nppbhag."),
    ("CLAUDE_CODE_OAUTH_TOKEN", "PYNHQR_PBQR_BNHGU_GBXRA"),
    ("CLAUDE_CODE_EXECUTABLE", "PYNHQR_PBQR_RKRPHGNOYR"),
    ("ANTHROPIC_AUTH_TOKEN", "NAGUEBCVP_NHGU_GBXRA"),
    ("opencode auth login", "bcrapbqr nhgu ybtva"),
    ("opencode/minimax-m3", "bcrapbqr/zvavznk-z3"),
    ("ANTHROPIC_API_KEY", "NAGUEBCVP_NCV_XRL"),
    ("CLAUDE_CONFIG_DIR", "PYNHQR_PBASVT_QVE"),
    ("claude auth login", "pynhqr nhgu ybtva"),
    ("OPENCODE_API_KEY", "BCRAPBQR_NCV_XRL"),
    ("XDG_CONFIG_HOME", "KQT_PBASVT_UBZR"),
    ("claude-sonnet-5", "pynhqr-fbaarg-5"),
    ("--agent-engine", "--ntrag-ratvar"),
    ("OPENAI_API_KEY", "BCRANV_NCV_XRL"),
    ("XDG_CACHE_HOME", "KQT_PNPUR_UBZR"),
    ("XDG_STATE_HOME", "KQT_FGNGR_UBZR"),
    ("kiro-cli login", "xveb-pyv ybtva"),
    ("CODEX_API_KEY", "PBQRK_NCV_XRL"),
    ("XDG_DATA_HOME", "KQT_QNGN_UBZR"),
    ("claude-opus-5", "pynhqr-bchf-5"),
    ("gpt-5.6-terra", "tcg-5.6-green"),
    ("mock-opencode", "zbpx-bcrapbqr"),
    ("KIRO_API_KEY", "XVEB_NCV_XRL"),
    ("kiro_default", "xveb_qrsnhyg"),
    ("openai-codex", "bcranv-pbqrk"),
    ("opencode-acp", "bcrapbqr-npc"),
    ("claude code", "pynhqr pbqr"),
    ("claude-code", "pynhqr-pbqr"),
    ("codex login", "pbqrk ybtva"),
    ("mock-claude", "zbpx-pynhqr"),
    ("CODEX_HOME", "PBQRK_UBZR"),
    ("CODEX_PATH", "PBQRK_CNGU"),
    ("claude-acp", "pynhqr-npc"),
    ("mock-codex", "zbpx-pbqrk"),
    ("sk-ant-api", "fx-nag-ncv"),
    ("anthropic", "naguebcvp"),
    ("codex-acp", "pbqrk-npc"),
    ("mock-kiro", "zbpx-xveb"),
    ("OpenCode", "BcraPbqr"),
    ("kiro-acp", "xveb-npc"),
    ("opencode", "bcrapbqr"),
    ("Claude", "Pynhqr"),
    ("claude", "pynhqr"),
    ("openai", "bcranv"),
    ("Codex", "Pbqrk"),
    ("clawd", "pynjq"),
    ("codex", "pbqrk"),
    ("Kiro", "Xveb"),
    ("kiro", "xveb"),
    ("node", "abqr"),
    ("acp", "npc"),
    ("v2", "i2"),
    ("quokka-acp/scripted-agent.mjs", "dhbxxn-npc/fpevcgrq-ntrag.zwf"),
    ("QUOKKA_EXECUTABLE", "DHBXXN_RKRPHGNOYR"),
    ("quokka sign-in", "dhbxxn fvta-va"),
    ("quokka-models", "dhbxxn-zbqryf"),
    ("QUOKKA_TOKEN", "DHBXXN_GBXRA"),
    ("mock-quokka", "zbpx-dhbxxn"),
    ("QUOKKA_HOME", "DHBXXN_UBZR"),
    ("quokka-acp", "dhbxxn-npc"),
    ("QUOKKA_KEY", "DHBXXN_XRL"),
    ("QUOKKA_API_KEY", "DHBXXN_NCV_XRL"),
    ("quokka-one", "dhbxxn-bar"),
    ("quokka cli", "dhbxxn pyv"),
    ("serve-acp", "freir-npc"),
    ("quokka", "dhbxxn"),
    ("Quokka", "Dhbxxn"),
    ("ANTHROPIC_BASE_URL", "NAGUEBCVP_ONFR_HEY"),
    ("ANTHROPIC_BEDROCK_BASE_URL", "NAGUEBCVP_ORQEBPX_ONFR_HEY"),
    ("ANTHROPIC_VERTEX_BASE_URL", "NAGUEBCVP_IREGRK_ONFR_HEY"),
    ("ANTHROPIC_VERTEX_PROJECT_ID", "NAGUEBCVP_IREGRK_CEBWRPG_VQ"),
    ("AWS_ACCESS_KEY_ID", "NJF_NPPRFF_XRL_VQ"),
    ("AWS_BEARER_TOKEN_BEDROCK", "NJF_ORNERE_GBXRA_ORQEBPX"),
    ("AWS_CONFIG_FILE", "NJF_PBASVT_SVYR"),
    ("AWS_PROFILE", "NJF_CEBSVYR"),
    ("AWS_REGION", "NJF_ERTVBA"),
    ("AWS_SECRET_ACCESS_KEY", "NJF_FRPERG_NPPRFF_XRL"),
    ("AWS_SESSION_TOKEN", "NJF_FRFFVBA_GBXRA"),
    ("AWS_SHARED_CREDENTIALS_FILE", "NJF_FUNERQ_PERQRAGVNYF_SVYR"),
    ("CLAUDE_CODE_USE_BEDROCK", "PYNHQR_PBQR_HFR_ORQEBPX"),
    ("CLAUDE_CODE_USE_VERTEX", "PYNHQR_PBQR_HFR_IREGRK"),
    ("CLOUD_ML_REGION", "PYBHQ_ZY_ERTVBA"),
    ("HTTPS_PROXY", "UGGCF_CEBKL"),
    ("NODE_EXTRA_CA_CERTS", "ABQR_RKGEN_PN_PREGF"),
    ("NO_PROXY", "AB_CEBKL"),
    ("OPENAI_BASE_URL", "BCRANV_ONFR_HEY"),
];

#[cfg(test)]
mod tests {
    use super::RENAMES;
    use crate::agents::vendors::{named, named_back, RENAMED};

    const SOURCES: &[&str] = &[
        include_str!("claude.rs"),
        include_str!("codex.rs"),
        include_str!("opencode.rs"),
        include_str!("kiro.rs"),
        include_str!("antigravity.rs"),
        #[cfg(feature = "fixture-agent")]
        include_str!("fixture.rs"),
    ];

    #[test]
    fn spec_agent_007_renamed_golden_equal_every_string_is_named() {
        for source in SOURCES {
            let mut opened = false;
            for line in source
                .lines()
                .map(str::trim)
                .filter(|line| !line.starts_with("//"))
            {
                let quotes = line.matches('"').count();
                let continued = usize::from(opened && line.starts_with('"'));
                let named_quotes = (line.matches("named(\"").count() + continued) * 2;
                assert_eq!(
                    quotes, named_quotes,
                    "a descriptor string not passed through named: {line}"
                );
                opened = line.ends_with("named(");
            }
        }
    }

    #[test]
    fn spec_agent_007_renamed_golden_equal_map_goes_back() {
        let mut renamed: Vec<&str> = RENAMES.iter().map(|(_, renamed)| *renamed).collect();
        renamed.sort_unstable();
        renamed.dedup();
        assert_eq!(renamed.len(), RENAMES.len());
        for (original, renamed) in RENAMES {
            assert_ne!(original, renamed);
            let now = named(original);
            assert_eq!(now, if RENAMED { *renamed } else { *original });
            assert_eq!(named_back(now), *original);
        }
    }
}
