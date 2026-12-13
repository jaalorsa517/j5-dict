import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type DictationMode = "fast_literal" | "ai_polished";
export type ThemePreference = "system" | "light" | "dark";
export type DictationPhase =
  | "idle"
  | "recording"
  | "transcribing"
  | "refining"
  | "injecting"
  | "error";

export type InjectionOutcome =
  | "injected_direct"
  | "pasted_via_clipboard"
  | "copied_only_elevated_target"
  | "copied_only_fallback";

export interface LanConnectionSettings {
  base_url: string;
  stt_model: string;
  llm_model: string;
  language: string;
  default_mode: DictationMode;
  hotkey_fast: string;
  hotkey_ai: string;
  push_to_talk: boolean;
  vad_threshold: number;
  fuzzy_threshold: number;
  has_api_key: boolean;
  theme: ThemePreference;
}

export interface DictationSnapshot {
  phase: DictationPhase;
  mode: DictationMode;
  profile_name: string;
  target_exe: string;
  message: string;
  theme: ThemePreference;
}

export interface ShortcutStatus {
  label: string;
  shortcut: string;
  registered: boolean;
  detail: string;
}

export interface EnvironmentDiagnostics {
  platform: {
    os: string;
    session_type: string;
    desktop: string;
    auto_paste_ready: boolean;
    tools: Record<string, boolean>;
  };
  shortcuts: ShortcutStatus[];
}

export interface ServerHealthReport {
  reachable: boolean;
  latency_ms: number;
  available_models: string[];
  message: string;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  release_url: string;
  message: string;
}

export interface VocabularyTerm {
  id: number;
  canonical: string;
  phonetic_aliases: string[];
  category: string;
  priority: number;
  enabled: boolean;
}

export interface NewVocabularyTerm {
  id: number | null;
  canonical: string;
  phonetic_aliases: string[];
  category: string;
  priority: number;
  enabled: boolean;
}

export interface AppProfile {
  id: number;
  name: string;
  exe_pattern: string;
  default_mode: DictationMode;
  categories: string[];
  style_prompt: string;
  enabled: boolean;
}

export interface DictationRecord {
  id: number;
  created_at: string;
  target_exe: string;
  profile_name: string;
  mode: DictationMode;
  audio_duration_ms: number;
  stt_latency_ms: number;
  llm_latency_ms: number;
  raw_text: string;
  final_text: string;
}

export type DictationUiEvent =
  | {
      kind: "phase_changed";
      phase: DictationPhase;
      mode: DictationMode;
      profile_name: string;
      target_exe: string;
      message: string;
    }
  | {
      kind: "audio_spectrum";
      levels: number[];
    }
  | {
      kind: "dictation_completed";
      record: DictationRecord;
      outcome: InjectionOutcome;
    }
  | {
      kind: "theme_changed";
      theme: ThemePreference;
    }
  | {
      kind: "navigate_tab";
      tab_id: string;
    };

export const j5Bridge = {
  getSettings: () => invoke<LanConnectionSettings>("get_settings"),

  saveSettings: (
    settings: LanConnectionSettings,
    newApiKey: string | null,
    clearApiKey = false
  ) =>
    invoke<LanConnectionSettings>("save_settings", {
      req: {
        settings,
        new_api_key: newApiKey,
        clear_api_key: clearApiKey,
      },
    }),

  testLanConnection: (
    settings: LanConnectionSettings | null,
    apiKey: string | null
  ) =>
    invoke<ServerHealthReport>("test_lan_connection", {
      req: { settings, api_key: apiKey },
    }),

  listMicrophones: () => invoke<string[]>("list_microphones"),

  listTerms: () => invoke<VocabularyTerm[]>("list_terms"),
  saveTerm: (term: NewVocabularyTerm) =>
    invoke<VocabularyTerm>("save_term", { term }),
  deleteTerm: (id: number) => invoke<void>("delete_term", { id }),

  learnCorrection: (wrongHeard: string, canonical: string, category: string) =>
    invoke<VocabularyTerm>("learn_correction", {
      req: { wrong_heard: wrongHeard, canonical, category },
    }),

  listProfiles: () => invoke<AppProfile[]>("list_profiles"),
  saveProfile: (profile: AppProfile) =>
    invoke<AppProfile>("save_profile", { profile }),
  deleteProfile: (id: number) => invoke<void>("delete_profile", { id }),

  listHistory: (limit = 50) =>
    invoke<DictationRecord[]>("list_history", { limit }),
  clearHistory: () => invoke<void>("clear_history"),

  exportVocabularyJson: () => invoke<string>("export_vocabulary_json"),
  importVocabularyJson: (rawJson: string) =>
    invoke<number>("import_vocabulary_json", { rawJson }),

  getDictationPhase: () => invoke<DictationPhase>("get_dictation_phase"),
  getDictationSnapshot: () =>
    invoke<DictationSnapshot>("get_dictation_snapshot"),
  getEnvironmentDiagnostics: () =>
    invoke<EnvironmentDiagnostics>("get_environment_diagnostics"),
  previewOverlay: () => invoke<void>("preview_overlay"),
  clearError: () => invoke<void>("clear_error"),
  toggleDictation: (mode: DictationMode | null = null) =>
    invoke<DictationRecord | null>("toggle_dictation", { mode }),
  cancelDictation: () => invoke<void>("cancel_dictation"),
  getAppVersion: () => invoke<string>("get_app_version"),
  checkForUpdates: () => invoke<UpdateCheckResult>("check_for_updates"),
  takePendingTab: () => invoke<string | null>("take_pending_tab"),
  exitApp: () => invoke<void>("exit_app"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  onDictationEvent: (
    handler: (evt: DictationUiEvent) => void
  ): Promise<UnlistenFn> =>
    listen<DictationUiEvent>("j5://dictation-event", (e) => handler(e.payload)),
};
