import { element, icon } from "./ui";

const key = "butai-theme";
const choices = { system: "端末に合わせる", light: "ライト", dark: "ダーク" };
type Choice = keyof typeof choices;

function preference(value: string | null): Choice {
  return value === "light" || value === "dark" ? value : "system";
}

export function themeControls(toggle: HTMLButtonElement, change: (dark: boolean) => void) {
  const device = matchMedia("(prefers-color-scheme: dark)");
  const root = document.documentElement;
  const color = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]')!;
  const field = element("fieldset");
  field.append(element("legend", "表示テーマ"));
  let choice: Choice = "system";
  try { choice = preference(localStorage.getItem(key)); } catch { /* Storage is optional. */ }

  function apply() {
    const dark = choice === "system" ? device.matches : choice === "dark";
    const changed = dark !== (root.dataset.theme === "dark");
    root.dataset.theme = dark ? "dark" : "light";
    color.content = getComputedStyle(root).getPropertyValue("--bg").trim();
    toggle.ariaLabel = toggle.title = dark ? "ライト表示に切り替える" : "ダーク表示に切り替える";
    toggle.replaceChildren(icon(dark ? "sun" : "moon"));
    for (const input of field.querySelectorAll("input")) input.checked = input.value === choice;
    if (changed) change(dark);
  }
  function select(value: Choice) {
    choice = value;
    try {
      if (value === "system") localStorage.removeItem(key);
      else localStorage.setItem(key, value);
    } catch { /* Retain this page's choice even if writes are blocked. */ }
    apply();
  }

  for (const value of Object.keys(choices) as Choice[]) {
    const row = element("label", choices[value]);
    const input = element("input");
    input.type = "radio";
    input.name = "theme";
    input.value = value;
    input.onchange = () => select(value);
    row.prepend(input);
    field.append(row);
  }
  toggle.onclick = () => select(root.dataset.theme === "dark" ? "light" : "dark");
  device.onchange = () => { if (choice === "system") apply(); };
  window.addEventListener("storage", event => {
    if (event.key !== key && event.key !== null) return;
    choice = preference(event.newValue);
    apply();
  });
  apply();
  toggle.hidden = false;
  return field;
}
