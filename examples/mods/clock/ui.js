// `MOD` is this mod's id and `pref(key)` reads its preferences.
const el = document.createElement("span");
el.id = "mod-clock";
el.style.cssText = "color:var(--muted);font-variant-numeric:tabular-nums;padding:0 6px";
document.querySelector("#mod-buttons").appendChild(el);

const tick = () => {
  el.textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: pref("seconds") ? "2-digit" : undefined });
};
tick();
setInterval(tick, 1000);

QB.addCommand({
  title: "Скопировать адрес вкладки",
  hint: "clock mod",
  run: () => {
    const t = QB.state.tabs.find((t) => t.id === QB.state.active);
    if (t) navigator.clipboard.writeText(t.url).then(() => QB.toast("Адрес скопирован"));
  },
});
