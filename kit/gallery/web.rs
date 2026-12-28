//! Browser history for the explorer. Native scenes use the same IDs on the command line.

use wasm_bindgen::{closure::Closure, prelude::wasm_bindgen};

use crate::{Kit, scenes};

#[wasm_bindgen(inline_js = "
export function sceneHash() { return location.hash.slice(1); }
export function pushScene(id) {
    const hash = '#' + id;
    if (location.hash !== hash) history.pushState(null, '', hash);
}
export function watchScenes(select) {
    const changed = () => select(sceneHash());
    window.addEventListener('popstate', changed);
    window.addEventListener('hashchange', changed);
}
")]
extern "C" {
    #[wasm_bindgen(js_name = sceneHash)]
    fn hash() -> String;
    #[wasm_bindgen(js_name = pushScene)]
    pub fn push(id: &str);
    #[wasm_bindgen(js_name = watchScenes)]
    fn watch(select: &Closure<dyn Fn(String)>);
}

pub fn scene() -> Option<scenes::Scene> {
    scenes::get(&hash())
}

pub fn setup(rt: &weft::Runtime<Kit>) {
    let proxy = rt.proxy();
    let choose = Closure::new(move |id: String| {
        proxy.send(move |s, a| {
            let scene = scenes::get(&id).unwrap_or_else(crate::default_scene);
            if s.scene.is_none_or(|current| current.id != scene.id) {
                crate::explorer::select(s, a, scene);
            }
        });
    });
    watch(&choose);
    choose.forget();
}
