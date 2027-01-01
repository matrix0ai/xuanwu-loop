import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import App from "./App";
import { RepoList } from "./components/RepoList";
import "./App.css";
import { initTheme } from "./lib/theme";

void initTheme();

const isRepoList = getCurrentWebviewWindow().label === "main";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isRepoList ? <RepoList /> : <App />}
  </React.StrictMode>,
);
