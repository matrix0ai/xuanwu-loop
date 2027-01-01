import { PREFERRED_CLI_OPTIONS, PreferredCliValue } from "../lib/preferredCli";
import { LLM_PROVIDER_OPTIONS, LlmProviderValue } from "../lib/llmProviders";
import { useState } from "react";

interface WorkspaceOnboardingSelectionProps {
  path: string;
  onConfirm: (cli: PreferredCliValue, llm: LlmProviderValue) => void;
  onCancel: () => void;
  error?: string | null;
}

export function WorkspaceOnboardingSelection({
  path,
  onConfirm,
  onCancel,
  error,
}: WorkspaceOnboardingSelectionProps) {
  const [cli, setCli] = useState<PreferredCliValue>("auto");
  const [llm, setLlm] = useState<LlmProviderValue>("auto");

  return (
    <div className="onboarding-center">
      <div className="onboarding-card wide">
        <h1>Set up this project</h1>
        <p className="onboarding-path-preview">
          Opening <code>{path}</code>
        </p>
        
        <div className="onboarding-selection-grid">
          {/* ... CLI options ... */}
          <div className="selection-group">
            <h3>Terminal CLI</h3>
            <div className="radio-list">
              {PREFERRED_CLI_OPTIONS.map((opt) => (
                <label key={opt.value} className={`selection-radio ${cli === opt.value ? 'active' : ''}`}>
                  <input
                    type="radio"
                    name="onboarding_cli"
                    value={opt.value}
                    checked={cli === opt.value}
                    onChange={() => setCli(opt.value)}
                  />
                  <div className="radio-info">
                    <span className="radio-label">{opt.label}</span>
                    <span className="radio-desc">{opt.description}</span>
                  </div>
                </label>
              ))}
            </div>
          </div>

          {/* ... LLM options ... */}
          <div className="selection-group">
            <h3>Local model</h3>
            <div className="radio-list">
              {LLM_PROVIDER_OPTIONS.map((opt) => (
                <label key={opt.value} className={`selection-radio ${llm === opt.value ? 'active' : ''}`}>
                  <input
                    type="radio"
                    name="onboarding_llm"
                    value={opt.value}
                    checked={llm === opt.value}
                    onChange={() => setLlm(opt.value)}
                  />
                  <div className="radio-info">
                    <span className="radio-label">{opt.label}</span>
                    <span className="radio-desc">{opt.description}</span>
                  </div>
                </label>
              ))}
            </div>
          </div>
        </div>

        {error && <p className="settings-error onboarding-error-alert">{error}</p>}

        <div className="onboarding-actions">
          <button className="onboarding-btn secondary" onClick={onCancel}>
            Close window
          </button>
          <button className="onboarding-btn primary" onClick={() => onConfirm(cli, llm)}>
            Start
          </button>
        </div>
      </div>
    </div>
  );
}
