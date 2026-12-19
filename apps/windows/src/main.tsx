import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import { I18nProvider } from "./i18n";
import "./tokens.generated.css";
import "./styles.css";

const render = () =>
  ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
      <I18nProvider>
        <App />
      </I18nProvider>
    </React.StrictMode>
  );

// Dynamic import so the fake-data demo backend never ships in the production bundle.
if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
  void import("./demo").then((m) => {
    m.installDemoBackend();
    render();
  });
} else {
  render();
}
