"use strict";
const loading = document.querySelector("#loading");
function failed() {
    loading.querySelector("span").textContent =
        "Не удалось запустить игру. Проверь поддержку WebGL и обнови страницу.";
}
window.addEventListener("error",failed);
window.addEventListener("unhandledrejection", failed);

// Bind only the three local storage operations used by this build.
miniquad_add_plugin({
    name:"quad_storage", version:65536,
    register_plugin({env}) {
        function read(key) {
            try { return localStorage.getItem(get_js_object(key)); }
            catch { return null; }
        }
        env.quad_storage_get = key => js_object(read(key));
        env.quad_storage_has_value = key => Number(read(key) !== null);
        env.quad_storage_set = (key, value) => {
            try { localStorage.setItem(get_js_object(key),get_js_object(value)); }
            catch (e) { console.warn("Local save unavailable", e); }
        };
    },
    on_init() {
        requestAnimationFrame(() => {
            loading.remove();
            canvas.focus();
        });
    },
});
canvas.addEventListener("contextmenu", e => e.preventDefault());
canvas.addEventListener("mousedown", () => canvas.focus());
function release() {
    if (!document.pointerLockElement && canvas.onkeydown) {
        for (const code of ["Escape","KeyW","KeyS","KeyA","KeyD","KeyQ","Space","ShiftLeft",
            "ArrowLeft","ArrowRight","ArrowUp","ArrowDown"]) {
            if (code === "Escape") canvas.dispatchEvent(new KeyboardEvent("keydown",{code}));
            canvas.dispatchEvent(new KeyboardEvent("keyup",{code}));
        }
    }
}
document.addEventListener("pointerlockchange",release);
window.addEventListener("blur",release);
load("rustyfyx.wasm");
