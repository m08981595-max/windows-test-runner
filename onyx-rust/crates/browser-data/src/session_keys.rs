// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مفاتيح جلسة Brave — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `browser/sessions/brave_session_keys.h` (حقوق 2026)
//! بثوابته الأربعة بترتيبها وتعليقاتها حرفيًا.
//!
//! قلب الجلسات واستعادتها عند Chromium كما هو؛ هنا
//! مفاتيح تخصيص Brave فقط. لا اختبار أصلي لهذا الملف
//! في اللقطة؛ اختبار أسفل الملف من عندنا على القيم
//! والترتيب.

// Keys used in SessionTab::extra_data to persist tree-tab
// node structure. All values are stored as plain strings.

/// The TreeTabNodeId of the tree node that owns this tab,
/// serialized as a base::Token 128-bit hex string.
///
/// يقابل `kBraveTreeNodeIdKey`.
pub const K_BRAVE_TREE_NODE_ID_KEY: &str = "brave_tree_node_id";

/// The TreeTabNodeId of the parent tree node, serialized
/// the same way. An empty string means this node is a root
/// (top-level) node.
///
/// يقابل `kBraveTreeParentNodeIdKey`.
pub const K_BRAVE_TREE_PARENT_NODE_ID_KEY: &str = "brave_tree_parent_node_id";

/// "1" if the tree node owning this tab is collapsed, "0"
/// otherwise. Only written for tabs that are the direct
/// current_value (kTab type) of their
/// TreeTabNodeTabCollection.
///
/// يقابل `kBraveTreeNodeCollapsedKey`.
pub const K_BRAVE_TREE_NODE_COLLAPSED_KEY: &str = "brave_tree_node_collapsed";

/// The URL a pinned tab is reset to. An empty string means
/// the tab has none.
///
/// يقابل `kBravePinnedTabUrlKey`.
pub const K_BRAVE_PINNED_TAB_URL_KEY: &str = "brave_pinned_tab_url";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_keys_are_literal_and_in_order() {
        assert_eq!(
            [
                K_BRAVE_TREE_NODE_ID_KEY,
                K_BRAVE_TREE_PARENT_NODE_ID_KEY,
                K_BRAVE_TREE_NODE_COLLAPSED_KEY,
                K_BRAVE_PINNED_TAB_URL_KEY,
            ],
            [
                "brave_tree_node_id",
                "brave_tree_parent_node_id",
                "brave_tree_node_collapsed",
                "brave_pinned_tab_url",
            ]
        );
    }
}
