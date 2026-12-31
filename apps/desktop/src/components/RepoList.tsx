import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

interface RepoRow {
  path: string;
  name: string;
  state: "running" | "blocked" | "idle" | "closed";
}

const MARK: Record<RepoRow["state"], string> = {
  running: "●",
  blocked: "▲",
  idle: "◐",
  closed: "○",
};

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

  const addFolder = async () => {
    const selected = await open({ directory: true, multiple: false, title: "Add project folder" });
    if (typeof selected === "string") openRepo(selected);
  };

  return (
    <div className="repo-list">
      <header>
        <h1>Xuanwu</h1>
        <button type="button" className="task-action-btn" onClick={() => void addFolder()}>
          Add folder
        </button>
      </header>
      {error ? <p className="settings-error">{error}</p> : null}
      {repos.length === 0 ? <p className="empty-log">No projects yet.</p> : null}
      <ul>
        {repos.map((repo) => (
          <li key={repo.path}>
            <button type="button" onClick={() => openRepo(repo.path)} title={repo.path}>
              <span className={`repo-mark ${repo.state}`} aria-hidden="true">
                {MARK[repo.state]}
              </span>
              <span className="repo-name">{repo.name}</span>
              <span className="repo-state">{repo.state}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
