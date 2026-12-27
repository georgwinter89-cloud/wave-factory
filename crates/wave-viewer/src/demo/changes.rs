//! The invented commits: each file's patch, from which the numbers and the balls on the rails come too.

use super::actor::at;
use crate::changes::{Commit, Touched};
use crate::gitlog::BranchLog;

/// A commit with the patch of each file.
pub struct Made {
    pub commit: Commit,
    patches: Vec<(&'static str, &'static str)>,
}

/// A commit on the branch of a lane, or on the main one where that is empty, `minutes` into the demo's day. `by` is the agent it names.
pub fn made(
    lane: &str,
    minutes: f64,
    hash: &str,
    by: &str,
    subject: &str,
    patches: &[(&'static str, &'static str)],
) -> Made {
    let file = |(path, patch): &(&'static str, &'static str)| {
        let count = |sign: char| patch.lines().filter(|l| l.starts_with(sign)).count() as u64;
        Touched {
            path: path.into(),
            added: Some(count('+')),
            removed: Some(count('-')),
        }
    };
    Made {
        commit: Commit {
            lane: lane.into(),
            hash: hash.into(),
            short: hash.into(),
            time: at(minutes) / 1000,
            merge: subject.starts_with("Merge "),
            agent: by.into(),
            subject: subject.into(),
            files: patches.iter().map(file).collect(),
        },
        patches: patches.to_vec(),
    }
}

/// One file's patch the way git prints it.
pub fn patch(all: &[Made], hash: &str, path: &str) -> Option<String> {
    let made = all.iter().find(|m| m.commit.hash == hash)?;
    let (_, body) = made.patches.iter().find(|(p, _)| *p == path)?;
    let old = if body.starts_with("@@ -0,0 ") {
        "/dev/null".into()
    } else {
        format!("a/{path}")
    };
    Some(format!(
        "diff --git a/{path} b/{path}\n--- {old}\n+++ b/{path}\n{body}"
    ))
}

/// The same commits as the logs of the branches.
pub fn logs(all: &[Made], wave: &str) -> Vec<BranchLog> {
    let mut out: Vec<BranchLog> = Vec::new();
    for c in all.iter().map(|m| &m.commit).filter(|c| !c.on_main()) {
        let parents = if c.merge {
            "0f0f0f0 1f1f1f1"
        } else {
            "0f0f0f0"
        };
        let line = format!("{}\t{}\t{parents}\t{}", c.short, c.time, c.subject);
        if let Some(log) = out.iter_mut().find(|l| l.rail == c.lane) {
            log.lines.push(line);
            continue;
        }
        out.push(BranchLog {
            branch: match c.lane.as_str() {
                "IN" => format!("int/{wave}"),
                id => format!("lane/{id}-{wave}"),
            },
            rail: c.lane.clone(),
            lines: vec![line],
        });
    }
    out
}

pub const LISTS: &str = "\
@@ -39,8 +39,15 @@ impl Parser<'_> {
     /// The items of a list, up to the line that ends it.
-    fn parse_items(&mut self) -> Vec<ListItem> {
+    fn parse_items(&mut self, level: usize) -> Vec<ListItem> {
         let mut items = Vec::new();
-        while let Some(line) = self.next_item() {
-            items.push(ListItem::new(line));
+        while let Some((indent, line)) = self.peek_item() {
+            match indent.cmp(&level) {
+                Ordering::Less => break,
+                Ordering::Greater if level < DEEPEST => {
+                    let inner = self.parse_items(indent);
+                    self.last(&mut items).children = inner;
+                }
+                _ => items.push(ListItem::new(self.take(line))),
+            }
         }
         items
     }
";

pub const TREE: &str = "\
@@ -15,4 +15,6 @@
 /// One item of a list.
 pub struct ListItem {
     pub text: Vec<Inline>,
+    /// The list inside it, empty for most.
+    pub children: Vec<ListItem>,
 }
";

pub const NESTED: &str = "\
@@ -0,0 +1,15 @@
+//! Lists inside lists.
+
+use inkwell_core::parse;
+
+#[test]
+fn a_nested_item_keeps_its_indent() {
+    let page = parse(\"- one\\n  - two\\n- three\\n\");
+    assert_eq!(page.lists[0].items.len(), 2);
+}
+
+#[test]
+fn a_text_with_too_many_levels_ends_at_the_deepest() {
+    let deep: String = (0..100).map(|n| format!(\"{}- x\\n\", \"  \".repeat(n))).collect();
+    assert_eq!(parse(&deep).depth(), 32);
+}
";

pub const MARKER: &str = "\
@@ -52,7 +52,8 @@ impl Parser<'_> {
                     let inner = self.parse_items(indent);
                     self.last(&mut items).children = inner;
                 }
-                _ => items.push(ListItem::new(self.take(line))),
+                // An empty item stays open: a list may follow it.
+                _ => items.push(ListItem::open(self.take(line))),
             }
         }
         items
";

pub const MARKER_TEST: &str = "\
@@ -61,3 +61,9 @@ fn a_quote_ends_a_list() {
     assert_eq!(page.lists.len(), 1);
 }
 
+#[test]
+fn an_empty_item_keeps_its_marker() {
+    let page = parse(\"-\\n  - a\\n\");
+    assert_eq!(page.lists[0].items[0].children.len(), 1);
+}
+
";

pub const WATCH: &str = "\
@@ -0,0 +1,17 @@
+//! Builds again when a file changes.
+
+use std::time::{Duration, SystemTime};
+
+/// Editors write a file twice when they save it.
+const QUIET: Duration = Duration::from_millis(50);
+
+pub fn watch(files: &Files, mut build: impl FnMut()) {
+    let mut last = SystemTime::now();
+    loop {
+        std::thread::sleep(QUIET * 4);
+        if let Some(t) = files.newest().filter(|t| *t > last && is_quiet(*t)) {
+            last = t;
+            build();
+        }
+    }
+}
";

pub const MAIN: &str = "\
@@ -28,5 +28,8 @@ fn main() -> ExitCode {
     let files = Files::below(&args.folder);
     build(&files);
+    if args.watch {
+        watch::watch(&files, || build(&files));
+    }
     ExitCode::SUCCESS
 }
 
";

pub const RENDER: &str = "\
@@ -74,7 +74,11 @@ impl Page {
     fn list(&mut self, items: &[ListItem], level: usize) {
         self.line(level, \"<ul>\");
         for item in items {
-            self.line(level, &format!(\"  <li>{}</li>\", self.inline(&item.text)));
+            self.line(level, &format!(\"  <li>{}\", self.inline(&item.text)));
+            if !item.children.is_empty() {
+                self.list(&item.children, level + 1);
+            }
+            self.line(level, \"  </li>\");
         }
         self.line(level, \"</ul>\");
     }
";

pub const ESCAPE: &str = "\
@@ -9,5 +9,6 @@ pub fn escape(text: &str) -> String {
         '<' => out.push_str(\"&lt;\"),
         '>' => out.push_str(\"&gt;\"),
         '&' => out.push_str(\"&amp;\"),
+        '\"' => out.push_str(\"&quot;\"),
         c => out.push(c),
     }
";

pub const INDENT: &str = "\
@@ -8,4 +8,7 @@ use inkwell_core::ListItem;
 
+/// What each level stands further in.
+const INDENT: &str = \"  \";
+
 pub struct Page {
     out: String,
 }
@@ -74,3 +77,3 @@ impl Page {
     fn line(&mut self, level: usize, text: &str) {
-        self.out.push_str(&\"  \".repeat(level));
+        self.out.push_str(&INDENT.repeat(level));
         self.out.push_str(text);
";

pub const ITEM_INDENT: &str = "\
@@ -79,7 +79,7 @@ impl Page {
         for item in items {
-            self.line(level, &format!(\"  <li>{}\", self.inline(&item.text)));
+            self.line(level + 1, &format!(\"<li>{}\", self.inline(&item.text)));
             if !item.children.is_empty() {
                 self.list(&item.children, level + 1);
             }
-            self.line(level, \"  </li>\");
+            self.line(level + 1, \"</li>\");
         }
";

pub const CARGO: &str = "\
@@ -12,3 +12,3 @@
 [dependencies]
 inkwell-core.workspace = true
-inkwell-html.workspace = true
+inkwell-html = { workspace = true, features = [\"nested\"] }
";

pub const LATER: &str = "\
@@ -8,3 +8,4 @@
 ## Later
 
 - A search over all pages.
+- A table may be wider than the text.
";

pub const CONTRACTS: &str = "\
@@ -6,2 +6,3 @@
 |---|---|---|---|---|
 | `parse` gives a `Page` and never fails: what it does not know is text | `crates/inkwell-core/src/tree.rs` | core | html, cli | `lists.rs` in `crates/inkwell-core/tests/` |
+| `ListItem::children` is the list inside an item, empty for most; the parser stops at 32 levels, so whoever walks the tree may call itself | `crates/inkwell-core/src/lists.rs` | core | html | `nested.rs` in `crates/inkwell-core/tests/` |
";
