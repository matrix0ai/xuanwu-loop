import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

interface RepoRow {
  path: string;
  name: string;
  state: "running" | "blocked" | "idle" | "closed";
}

import { XuanwuMark } from "./XuanwuMark";

/** RFC 0017: the standalone repo list window. */
export function RepoList() {
  const [repos, setRepos] = useState<RepoRow[]>([]);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(() => {
    invoke<RepoRow[]>("list_repos")
      .then(setRepos)
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    refresh();
    // ponytail: polling; switch to state events if the list grows large.
    const id = window.setInterval(refresh, 2000);
    return () => window.clearInterval(id);
  }, [refresh]);

  const openRepo = (path: string) => {
    setError(null);
    invoke("open_repo", { path })
      .then(refresh)
      .catch((e) => setError(String(e)));
  };

  const removeRepo = (path: string) => {
    setError(null);
    invoke("remove_repo", { path })
      .then(refresh)
      .catch((e) => setError(String(e)));
  };

  const addFolder = async () => {
    const selected = await open({ directory: true, multiple: false, title: "Add project folder" });
    if (typeof selected === "string") openRepo(selected);
  };

  return (
    <div className="repo-list">
      <header>
        <h1>
          <XuanwuMark size={26} />
          Xuanwu
        </h1>
        <button type="button" className="repo-add" onClick={() => void addFolder()}>
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M6 1v10M1 6h10" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
          </svg>
          Add folder
        </button>
      </header>
      {error ? <p className="settings-error">{error}</p> : null}
      {repos.length === 0 ? (
        <p className="repo-empty">No projects yet. Add a folder to start a loop in it.</p>
      ) : null}
      <ul>
        {repos.map((repo) => (
          <li key={repo.path} className="repo-item">
            <button type="button" className="repo-row" onClick={() => openRepo(repo.path)} title={repo.path}>
              {repo.state === "running" ? (
                <XuanwuMark size={18} />
              ) : (
                <span className={`repo-mark ${repo.state}`} aria-hidden="true" />
              )}
              <span>
                <span className="repo-name">{repo.name}</span>
                <span className="repo-path">
                  <bdi>{repo.path}</bdi>
                </span>
              </span>
              <span className={`repo-state ${repo.state}`}>{repo.state}</span>
            </button>
            <button
              type="button"
              className="repo-remove"
              onClick={() => removeRepo(repo.path)}
              aria-label={`Remove ${repo.name} from the list`}
              title={
                repo.state === "closed"
                  ? "Remove from list (files are kept)"
                  : "Remove from list and close its window (files are kept)"
              }
            >
              <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                <path d="M1 1l8 8M9 1L1 9" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
              </svg>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
