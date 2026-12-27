import { createApp } from "vue";
import App from "./App.vue";
import StickyNote from "./StickyNote.vue";
import "./styles/tokens.css";
import "./styles/desktop-fonts.css";

const params = new URLSearchParams(window.location.search);

if (params.get("sticky") === "1") {
  document.documentElement.dataset.window = "sticky";
  createApp(StickyNote).mount("#app");
} else {
  createApp(App).mount("#app");
}