import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import Landing from "./Landing.vue";
import Tabs from "./Tabs.vue";
import InstallLine from "./InstallLine.vue";
import "./custom.css";

// the home page is one component; InstallLine is also used on the Install page
export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component("InstallLine", InstallLine);
    app.component("Landing", Landing);
    app.component("Tabs", Tabs);
  },
} satisfies Theme;
