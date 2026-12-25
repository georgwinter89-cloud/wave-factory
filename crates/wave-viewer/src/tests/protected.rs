//! Whether the page of tests says that the project is protected.

use super::computer::{Test, Trouble};
use super::server::of_ctx;
use super::{CONFIG, Disk, RUN, agent, args};
use crate::computer::Computer;
use crate::ctx::Ctx;
use crate::project::Project;
use serde_json::json;
use std::sync::Arc;

/// Without protection nobody writes the tests down, and an empty list has to say why.
#[test]
fn the_page_hears_whether_the_project_is_protected() {
    let asked = |trouble: Trouble, is_on: bool| {
        let d = Disk::configured();
        d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
        d.run(&d.root(), RUN, &[agent(1, "build PA", "", 0, 60)]);
        let computer = Test::new(&d.root(), CONFIG, trouble);
        if !is_on {
            computer.unprotect(&d.root()).unwrap();
        }
        let ctx = d.ctx_on(Arc::new(computer));
        of_ctx(&d, ctx).json(&format!("/api/tests?run={RUN}"))["protected"].clone()
    };
    assert_eq!(asked(Trouble::default(), true), json!(true));
    assert_eq!(asked(Trouble::default(), false), json!(false));
    let broken = Trouble {
        broken: true,
        ..Trouble::default()
    };
    assert_eq!(asked(broken, true), json!(null));
}

/// The project can be a folder inside the checkout, and the checkout is what is protected.
#[test]
fn a_project_inside_a_protected_checkout_is_protected() {
    let d = Disk::new();
    let inner = d.root().join("tools/app");
    d.write(&inner.join(wave_factory::config::FILE), CONFIG);
    d.launched(&inner, RUN, args("small", &inner, &[("PA", "")]));
    d.run(&inner, RUN, &[agent(1, "build PA", "", 0, 60)]);
    let computer = Test::new(&d.root(), CONFIG, Trouble::default());
    let settings = computer.settings().unwrap();
    assert!(settings.protects(&d.root()) && !settings.protects(&inner));
    let found = Project::find(&inner, &d.base().join("state"));
    let project = found.unwrap().0;
    let (rules, _) = crate::setup(&project, &d.base());
    let ctx = Ctx::new(project, rules, d.claude(), d.base(), Arc::new(computer));
    let v = of_ctx(&d, ctx).json(&format!("/api/tests?run={RUN}"));
    assert_eq!(v["protected"], json!(true));
}
