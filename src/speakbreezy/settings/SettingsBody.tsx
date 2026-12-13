// The page the settings window shows (mocks/settings-v3.html).
import React from "react";
import { DebugSettings } from "@/components/settings";
import type { OnboardingStep } from "@/components/onboarding/onboardingStore";
import {
  AppPage,
  CustomModesPage,
  HistoryPage,
  HomePage,
  KeysPage,
  LlmPage,
  MicPage,
  ModelPage,
  PastePage,
  RulesPage,
  type SettingsPage,
} from "./pages";

export interface DebugHandlers {
  onPreviewOnboarding: (step: OnboardingStep) => void;
  onRunOnboarding: () => void;
  onRunModelMigration: () => void;
}

export const SettingsBody: React.FC<{
  page: SettingsPage;
  onPage: (page: SettingsPage) => void;
  debug: DebugHandlers;
}> = ({ page, onPage, debug }) => {
  switch (page) {
    case "home":
      return <HomePage onPage={onPage} />;
    case "history":
      return <HistoryPage onPage={onPage} />;
    case "keys":
      return <KeysPage />;
    case "custom":
      return <CustomModesPage onPage={onPage} />;
    case "mic":
      return <MicPage />;
    case "model":
      return <ModelPage />;
    case "rules":
      return <RulesPage />;
    case "llm":
      return <LlmPage />;
    case "paste":
      return <PastePage onPage={onPage} />;
    case "app":
      return <AppPage />;
    case "debug":
      return <DebugSettings {...debug} />;
  }
};
