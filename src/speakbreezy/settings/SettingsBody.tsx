import React from "react";
import { DebugSettings } from "@/components/settings";
import type { OnboardingStep } from "@/components/onboarding/onboardingStore";
import {
  AppPage,
  CommandPage,
  HistoryPage,
  KeysPage,
  LlmPage,
  ModelsPage,
  PastePage,
  VoicePage,
  WordsPage,
} from "./pages";
import type { SettingsPage } from "./SettingsNav";

export interface DebugHandlers {
  onPreviewOnboarding: (step: OnboardingStep) => void;
  onRunOnboarding: () => void;
  onRunModelMigration: () => void;
}

/** The page the table of contents points at. */
export const SettingsBody: React.FC<{
  page: SettingsPage;
  onPage: (page: SettingsPage) => void;
  debug: DebugHandlers;
}> = ({ page, onPage, debug }) => {
  switch (page) {
    case "keys":
      return <KeysPage />;
    case "voice":
      return <VoicePage onPage={onPage} />;
    case "models":
      return <ModelsPage onPage={onPage} />;
    case "words":
      return <WordsPage />;
    case "llm":
      return <LlmPage />;
    case "command":
      return <CommandPage />;
    case "paste":
      return <PastePage />;
    case "history":
      return <HistoryPage />;
    case "app":
      return <AppPage />;
    case "debug":
      return <DebugSettings {...debug} />;
  }
};
