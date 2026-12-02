// The SpeakBreezy settings pages (mocks/settings-v2.html). They arrange
// upstream's setting rows by what the user is doing; where each of today's
// settings went is the table at the end of the mock.
import React from "react";
import { useTranslation } from "react-i18next";
import { type } from "@tauri-apps/plugin-os";
import { ShieldCheck } from "lucide-react";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { Button } from "@/components/ui/Button";
import {
  AboutSettings,
  AudioFeedback,
  ChannelSelector,
  ChineseScriptSetting,
  CustomWords,
  FillerWordRemoval,
  HistoryLimit,
  HistorySettings,
  MicrophoneSelector,
  ModelsSettings,
  ModelUnloadTimeoutSetting,
  OutputDeviceSelector,
  PostProcessingSettings,
  PostProcessingToggle,
  PreferredLanguages,
  RecordingRetentionPeriodSelector,
  ShortcutActivationSetting,
  ShortcutInput,
  ShowOverlay,
  AutostartToggle,
  StartHidden,
} from "@/components/settings";
import { isChinese } from "@/lib/utils/languageSuggestions";
import { ModelSettingsCard } from "@/components/settings/general/ModelSettingsCard";
import { MuteWhileRecording } from "@/components/settings/MuteWhileRecording";
import { VolumeSlider } from "@/components/settings/VolumeSlider";
import { VoiceActivityDetection } from "@/components/settings/VoiceActivityDetection";
import { LongFormChunking } from "@/components/settings/LongFormChunking";
import { VadBackendSelector } from "@/components/settings/VadBackendSelector";
import { LazyStreamClose } from "@/components/settings/LazyStreamClose";
import { AirPodsMode } from "@/components/settings/AirPodsMode";
import { AccelerationSelector } from "@/components/settings/AccelerationSelector";
import { LanguageDetection } from "@/components/settings/LanguageDetection";
import { PasteMethodSetting } from "@/components/settings/PasteMethod";
import { AppendTrailingSpace } from "@/components/settings/AppendTrailingSpace";
import { TypingToolSetting } from "@/components/settings/TypingTool";
import { ShowTrayIcon } from "@/components/settings/ShowTrayIcon";
import { ExperimentalToggle } from "@/components/settings/ExperimentalToggle";
import { HoldThreshold } from "@/components/settings/debug/HoldThreshold";
import { KeyboardImplementationSelector } from "@/components/settings/debug/KeyboardImplementationSelector";
import { KeyboardDiagnostic } from "@/components/settings/debug/KeyboardDiagnostic";
import { PasteDelay } from "@/components/settings/debug/PasteDelay";
import { ReliablePasteToggle } from "@/components/settings/debug/ReliablePaste";
import { KeepRecordings } from "@/speakbreezy/KeepRecordings";
import { Details, InfoRow, PageTitle, Tag } from "./parts";
import type { SettingsPage } from "./SettingsNav";

const row = { descriptionMode: "tooltip", grouped: true } as const;

const useExperimental = () => {
  const { getSetting } = useSettings();
  return getSetting("experimental_enabled") ?? false;
};

const Page: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div className="w-full max-w-3xl space-y-6">{children}</div>
);

export const KeysPage: React.FC = () => {
  const { t } = useTranslation();
  const experimental = useExperimental();
  const isLinux = type() === "linux";
  return (
    <Page>
      <PageTitle title={t("speakbreezy.settings.nav.keys")} />
      <SettingsGroup title={t("speakbreezy.settings.keys.modes")}>
        <ShortcutInput shortcutId="transcribe" grouped />
        <InfoRow
          title={t("speakbreezy.settings.keys.command")}
          description={t("speakbreezy.settings.keys.commandLater")}
          right={<Tag>{t("speakbreezy.settings.soon")}</Tag>}
        />
        <InfoRow
          title={t("speakbreezy.settings.keys.shell")}
          description={t("speakbreezy.settings.keys.shellLater")}
          right={<Tag>{t("speakbreezy.settings.soon")}</Tag>}
        />
      </SettingsGroup>
      <p className="-mt-4 text-xs text-ink-3">
        {t("speakbreezy.settings.keys.note")}
      </p>
      <SettingsGroup title={t("speakbreezy.settings.keys.pressing")}>
        <ShortcutActivationSetting {...row} />
        {/* Cancel shortcut stays hidden on Linux (upstream: dynamic shortcut instability). */}
        {!isLinux && <ShortcutInput shortcutId="cancel" grouped />}
      </SettingsGroup>
      <SettingsGroup title={t("speakbreezy.settings.keys.overlay")}>
        <ShowOverlay {...row} />
      </SettingsGroup>
      <Details summary={t("speakbreezy.settings.keys.more")}>
        <HoldThreshold {...row} />
        {experimental && <KeyboardImplementationSelector {...row} />}
        <KeyboardDiagnostic />
      </Details>
    </Page>
  );
};

export const VoicePage: React.FC<{ onPage: (p: SettingsPage) => void }> = ({
  onPage,
}) => {
  const { t } = useTranslation();
  const { audioFeedbackEnabled, getSetting } = useSettings();
  const { currentModel, models } = useModelStore();
  const experimental = useExperimental();
  const model = models.find((m) => m.id === currentModel);
  // Only for Chinese speakers, or anyone who already picked a script (as upstream).
  const speaksChinese =
    (getSetting("spoken_languages") ?? []).some(isChinese) ||
    (getSetting("chinese_script") ?? "as_transcribed") !== "as_transcribed";
  return (
    <Page>
      <PageTitle title={t("speakbreezy.settings.nav.voice")} />
      <SettingsGroup title={t("speakbreezy.settings.voice.mic")}>
        <MicrophoneSelector {...row} />
        <MuteWhileRecording {...row} />
      </SettingsGroup>
      <SettingsGroup title={t("speakbreezy.settings.voice.recognition")}>
        <PreferredLanguages {...row} />
        {speaksChinese && <ChineseScriptSetting {...row} />}
        <InfoRow
          title={t("speakbreezy.settings.voice.model")}
          description={
            model
              ? t("speakbreezy.settings.voice.modelLocal", { name: model.name })
              : t("speakbreezy.settings.noModel")
          }
          right={
            <Button
              variant="outline"
              size="sm"
              onClick={() => onPage("models")}
            >
              {t("speakbreezy.settings.voice.modelList")}
            </Button>
          }
        />
      </SettingsGroup>
      <SettingsGroup title={t("speakbreezy.settings.voice.sound")}>
        <AudioFeedback {...row} />
        <OutputDeviceSelector {...row} disabled={!audioFeedbackEnabled} />
        <VolumeSlider disabled={!audioFeedbackEnabled} />
      </SettingsGroup>
      <Details summary={t("speakbreezy.settings.voice.more")}>
        <ChannelSelector {...row} />
        <VoiceActivityDetection {...row} />
        <LongFormChunking {...row} />
        {experimental && <VadBackendSelector {...row} />}
        {experimental && <LazyStreamClose {...row} />}
        {experimental && <AirPodsMode {...row} />}
      </Details>
    </Page>
  );
};

export const ModelsPage: React.FC<{ onPage: (p: SettingsPage) => void }> = ({
  onPage,
}) => {
  const { t } = useTranslation();
  const experimental = useExperimental();
  return (
    <div className="flex h-full w-full max-w-3xl flex-col gap-4">
      <button
        type="button"
        onClick={() => onPage("voice")}
        className="self-start text-xs text-ink-3 hover:text-text cursor-pointer"
      >
        ‹ {t("speakbreezy.settings.nav.voice")}
      </button>
      <ModelSettingsCard />
      <div className="min-h-0 flex-1">
        <ModelsSettings onChangeLanguages={() => onPage("voice")} />
      </div>
      <Details summary={t("speakbreezy.settings.models.more")}>
        <ModelUnloadTimeoutSetting {...row} />
        {experimental && <AccelerationSelector {...row} />}
        {experimental && <LanguageDetection {...row} />}
      </Details>
    </div>
  );
};

export const WordsPage: React.FC = () => {
  const { t } = useTranslation();
  return (
    <Page>
      <PageTitle
        title={t("speakbreezy.settings.nav.words")}
        lead={t("speakbreezy.settings.words.lead")}
      />
      <SettingsGroup title={t("speakbreezy.settings.words.rules")}>
        <InfoRow
          title={t("speakbreezy.settings.words.userLayer")}
          description={t("speakbreezy.settings.words.userLayerPath")}
          right={
            <Button
              variant="outline"
              size="sm"
              onClick={() => commands.openAppDataDir()}
            >
              {t("speakbreezy.settings.words.openFolder")}
            </Button>
          }
        />
        <FillerWordRemoval {...row} />
      </SettingsGroup>
      <p className="-mt-4 text-xs text-ink-3">
        {t("speakbreezy.settings.words.layersLater")}
      </p>
      <SettingsGroup title={t("speakbreezy.settings.words.vocabulary")}>
        <CustomWords {...row} />
      </SettingsGroup>
    </Page>
  );
};

export const LlmPage: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const enabled = getSetting("post_process_enabled") ?? false;
  return (
    <Page>
      <PageTitle
        title={t("speakbreezy.settings.nav.llm")}
        lead={t("speakbreezy.settings.llm.lead")}
      />
      <div className="grid grid-cols-2 gap-6 rounded-md border border-line-strong px-4 py-3 text-sm">
        <div>
          <h2 className="mb-1 font-semibold">
            {t("speakbreezy.settings.llm.sends")}
          </h2>
          <ul className="list-disc ps-4 text-ink-2">
            <li>{t("speakbreezy.settings.llm.sendsText")}</li>
            <li>{t("speakbreezy.settings.llm.sendsWords")}</li>
          </ul>
        </div>
        <div>
          <h2 className="mb-1 font-semibold">
            {t("speakbreezy.settings.llm.keeps")}
          </h2>
          <ul className="list-disc ps-4 text-ink-2">
            <li>{t("speakbreezy.settings.llm.keepsAudio")}</li>
            <li>{t("speakbreezy.settings.llm.keepsFiles")}</li>
          </ul>
        </div>
      </div>
      <SettingsGroup>
        <PostProcessingToggle {...row} />
      </SettingsGroup>
      {enabled && <PostProcessingSettings />}
    </Page>
  );
};

export const CommandPage: React.FC = () => {
  const { t } = useTranslation();
  return (
    <Page>
      <PageTitle title={t("speakbreezy.settings.nav.command")} />
      <div className="rounded-md bg-wash px-4 py-3 text-sm">
        <p className="font-semibold">
          {t("speakbreezy.settings.command.soonTitle")}
        </p>
        <p className="text-ink-2">
          {t("speakbreezy.settings.command.soonBody")}
        </p>
      </div>
    </Page>
  );
};

export const PastePage: React.FC = () => {
  const { t } = useTranslation();
  const guard = (key: string) => (
    <InfoRow
      icon={<ShieldCheck size={14} />}
      title={t(`speakbreezy.settings.paste.${key}`)}
      description={t(`speakbreezy.settings.paste.${key}Detail`)}
    />
  );
  return (
    <Page>
      <PageTitle title={t("speakbreezy.settings.nav.paste")} />
      <SettingsGroup title={t("speakbreezy.settings.paste.how")}>
        <PasteMethodSetting {...row} />
        <AppendTrailingSpace {...row} />
      </SettingsGroup>
      <p className="-mt-4 text-xs text-ink-3">
        {t("speakbreezy.settings.paste.scriptNote")}
      </p>
      <SettingsGroup title={t("speakbreezy.settings.paste.guards")}>
        {guard("guardTarget")}
        {guard("guardOneLine")}
        {guard("guardClipboard")}
        {guard("guardEnter")}
      </SettingsGroup>
      <Details summary={t("speakbreezy.settings.paste.more")}>
        <PasteDelay {...row} />
        <PasteDelay
          {...row}
          settingKey="paste_delay_after_ms"
          labelKey="settings.debug.pasteDelayAfter.title"
          descriptionKey="settings.debug.pasteDelayAfter.description"
        />
        <ReliablePasteToggle {...row} />
        <TypingToolSetting {...row} />
      </Details>
    </Page>
  );
};

export const HistoryPage: React.FC = () => {
  const { t } = useTranslation();
  return (
    <Page>
      <HistorySettings />
      <SettingsGroup title={t("speakbreezy.settings.history.keep")}>
        <RecordingRetentionPeriodSelector {...row} />
        <KeepRecordings {...row} />
      </SettingsGroup>
      <Details summary={t("speakbreezy.settings.history.more")}>
        <HistoryLimit {...row} />
      </Details>
    </Page>
  );
};

export const AppPage: React.FC = () => {
  const { t } = useTranslation();
  return (
    <Page>
      <PageTitle title={t("speakbreezy.settings.nav.app")} />
      <SettingsGroup title={t("speakbreezy.settings.app.start")}>
        <AutostartToggle {...row} />
        <StartHidden {...row} />
        <ShowTrayIcon {...row} />
      </SettingsGroup>
      <AboutSettings />
      <Details summary={t("speakbreezy.settings.app.more")}>
        <ExperimentalToggle {...row} />
      </Details>
    </Page>
  );
};
