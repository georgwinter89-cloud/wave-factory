//! The one picture of the invented wave: how the page shows a list, drawn before and after the lists got their levels.

use crate::changes::{Blob, Side};

pub const FILE: &str = "docs/list.svg";

const BEFORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180" viewBox="0 0 320 180">
  <rect width="320" height="180" rx="10" fill="#fbf7ee"/>
  <g fill="#2f4858">
    <circle cx="36" cy="44" r="5"/>
    <rect x="54" y="38" width="150" height="12" rx="6"/>
    <circle cx="36" cy="76" r="5"/>
    <rect x="54" y="70" width="110" height="12" rx="6"/>
    <circle cx="36" cy="108" r="5"/>
    <rect x="54" y="102" width="130" height="12" rx="6"/>
    <circle cx="36" cy="140" r="5"/>
    <rect x="54" y="134" width="170" height="12" rx="6"/>
  </g>
</svg>
"##;

const AFTER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180" viewBox="0 0 320 180">
  <rect width="320" height="180" rx="10" fill="#fbf7ee"/>
  <g fill="#2f4858">
    <circle cx="36" cy="44" r="5"/>
    <rect x="54" y="38" width="150" height="12" rx="6"/>
    <circle cx="68" cy="76" r="5" fill="#d1495b"/>
    <rect x="86" y="70" width="110" height="12" rx="6" fill="#d1495b"/>
    <circle cx="68" cy="108" r="5" fill="#d1495b"/>
    <rect x="86" y="102" width="130" height="12" rx="6" fill="#d1495b"/>
    <circle cx="36" cy="140" r="5"/>
    <rect x="54" y="134" width="170" height="12" rx="6"/>
  </g>
</svg>
"##;

pub const PATCH: &str = r##"@@ -3,10 +3,10 @@
   <g fill="#2f4858">
     <circle cx="36" cy="44" r="5"/>
     <rect x="54" y="38" width="150" height="12" rx="6"/>
-    <circle cx="36" cy="76" r="5"/>
-    <rect x="54" y="70" width="110" height="12" rx="6"/>
-    <circle cx="36" cy="108" r="5"/>
-    <rect x="54" y="102" width="130" height="12" rx="6"/>
+    <circle cx="68" cy="76" r="5" fill="#d1495b"/>
+    <rect x="86" y="70" width="110" height="12" rx="6" fill="#d1495b"/>
+    <circle cx="68" cy="108" r="5" fill="#d1495b"/>
+    <rect x="86" y="102" width="130" height="12" rx="6" fill="#d1495b"/>
     <circle cx="36" cy="140" r="5"/>
     <rect x="54" y="134" width="170" height="12" rx="6"/>
   </g>
"##;

/// The first bytes of the picture on one side of its change.
pub fn blob(side: Side, most: usize) -> Blob {
    let text = match side {
        Side::Before => BEFORE,
        Side::After => AFTER,
    };
    Blob {
        bytes: text.as_bytes()[..text.len().min(most)].to_vec(),
        size: text.len() as u64,
    }
}
