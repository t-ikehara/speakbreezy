// The SpeakBreezy settings pages (mocks/settings-v3.html). Our layout and
// pieces around upstream's setting rows, which still read and write the
// settings.
import React from "react";
import { useTranslation } from "react-i18next";
import { type } from "@tauri-apps/plugin-os";
import type { NoticeCode } from "@/bindings";
import { commands } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { noticeDisplay } from "@/lib/notices";
import { isChinese } from "@/lib/utils/languageSuggestions";
import { useNoticeStore } from "@/stores/noticeStore";
import NoticeChip from "@/components/footer/NoticeChip";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import {
  AboutSettings,
  AudioFeedback,
  AutostartToggle,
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
  StartHidden,
} from "@/components/settings";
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
import { ClipboardHandlingSetting } from "@/components/settings/ClipboardHandling";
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
import { UPSTREAM_NAME } from "@/speakbreezy/brand";
import { BulkAdd } from "./BulkAdd";
import { LearnedList } from "./LearnedList";
import { GoToRules } from "../history/ApplyLogPanel";
import { StandardList } from "./StandardList";
import { UnfixedList } from "./UnfixedList";
import { LlmCorrection } from "./LlmCorrection";
import { KeyCap, Mark, ModeCapsule, ModeChip } from "./marks";
import {
  Band,
  Details,
  LinkRow,
  Note,
  PageTitle,
  Pledge,
  Pledges,
  Row,
  Section,
  Soon,
  TextButton,
} from "./parts";
import { useStatus, useStatusText } from "./status";

export type SettingsPage =
  | "home"
  | "history"
  | "keys"
  | "mic"
  | "model"
  | "rules"
  | "llm"
  | "paste"
  | "app"
  | "debug";

type GoTo = { onPage: (page: SettingsPage) => void };

const row = { descriptionMode: "inline", grouped: true } as const;

const useExperimental = () => {
  const { getSetting } = useSettings();
  return getSetting("experimental_enabled") ?? false;
};

const Page: React.FC<{ title?: string; children: React.ReactNode }> = ({
  title,
  children,
}) => (
  <div className="w-full pb-6">
    {title && <PageTitle>{title}</PageTitle>}
    {children}
  </div>
);

/** The notice behind a status, as a band at the top of its page. */
const NoticeBand: React.FC<{ code: NoticeCode }> = ({ code }) => {
  const { t } = useTranslation();
  const notice = useNoticeStore((s) => s.notices.find((n) => n.code === code));
  if (!notice) return null;
  const display = noticeDisplay(code);
  return (
    <Band
      mark={notice.level === "error" ? "fail" : "warn"}
      title={t(display.title)}
    >
      {display.explanation && <p>{display.explanation(t)}</p>}
      {notice.detail && (
        <p className="text-sb-caption text-ink-2">{notice.detail}</p>
      )}
    </Band>
  );
};

/** What "keep" promises, written once for Home's count and the Paste page. */
const PROMISES = [
  ["enter", "enterDetail"],
  ["target", "targetDetail"],
  ["oneLine", "oneLineDetail"],
  ["audio", null],
  ["llm", "llmDetail"],
] as const;

export const HomePage: React.FC<GoTo> = ({ onPage }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const status = useStatus();
  const text = useStatusText(status);
  const binding = getSetting("bindings")?.transcribe?.current_binding ?? "";
  const mic = getSetting("selected_microphone");
  const percent =
    status.download && status.download.totalMb > 0
      ? Math.round(
          (status.download.downloadedMb / status.download.totalMb) * 100,
        )
      : null;
  return (
    <Page>
      <div className="flex items-start gap-4 pt-2">
        <span className="-mt-0.5">
          <Mark kind={status.mark} size={40} />
        </span>
        <div className="min-w-0 flex-1">
          <h1 className="font-sb-display text-sb-title font-semibold">
            {text.title}
          </h1>
          <p className="mt-1 text-ink-2">{text.body}</p>
          {percent !== null && (
            <div
              role="progressbar"
              aria-valuenow={percent}
              aria-valuemin={0}
              aria-valuemax={100}
              className="mt-2.5 h-1 overflow-hidden rounded-full bg-line-strong"
            >
              <div
                className="h-full rounded-full bg-text"
                style={{ width: `${percent}%` }}
              />
            </div>
          )}
          <div className="mt-3 flex flex-wrap items-center gap-3">
            {status.page && text.action && (
              <Button variant="primary" onClick={() => onPage(status.page!)}>
                {text.action}
              </Button>
            )}
            <NoticeChip />
          </div>
        </div>
      </div>

      <div className="mt-6">
        <Section title={t("speakbreezy.settings.home.current")}>
          <LinkRow
            icon="keyboard"
            title={t("speakbreezy.settings.home.key")}
            value={
              binding ? (
                <KeyCap>{formatKeyCombination(binding, osType)}</KeyCap>
              ) : (
                t("speakbreezy.settings.home.none")
              )
            }
            onClick={() => onPage("keys")}
          />
          <LinkRow
            icon="globe"
            title={t("speakbreezy.settings.home.model")}
            value={status.modelName ?? t("speakbreezy.settings.home.none")}
            onClick={() => onPage("model")}
          />
          <LinkRow
            icon="mic"
            title={t("speakbreezy.settings.home.mic")}
            value={
              !mic || mic === "default"
                ? t("speakbreezy.settings.home.micDefault")
                : mic
            }
            onClick={() => onPage("mic")}
          />
        </Section>
      </div>
      <div className="mt-3">
        <Section>
          <LinkRow
            lead={<Mark kind="lock" />}
            title={t("speakbreezy.settings.home.promises")}
            value={t("speakbreezy.settings.home.promisesCount", {
              n: PROMISES.length,
            })}
            onClick={() => onPage("paste")}
          />
        </Section>
      </div>
      <div className="mt-3">
        <Section>
          <LinkRow
            title={t("speakbreezy.settings.home.soonTitle")}
            description={t("speakbreezy.settings.home.soonBody")}
            value={
              <>
                <ModeChip mode="cmd" />
                <ModeChip mode="shell" />
              </>
            }
            onClick={() => onPage("keys")}
          />
        </Section>
      </div>
    </Page>
  );
};

export const HistoryPage: React.FC<GoTo> = ({ onPage }) => {
  const { t } = useTranslation();
  return (
    <Page>
      <GoToRules.Provider value={() => onPage("rules")}>
        <HistorySettings />
      </GoToRules.Provider>
      <div className="mt-5">
        <Section title={t("speakbreezy.settings.history.keep")}>
          <RecordingRetentionPeriodSelector {...row} />
          <HistoryLimit {...row} />
          <KeepRecordings {...row} />
        </Section>
      </div>
    </Page>
  );
};

export const KeysPage: React.FC = () => {
  const { t } = useTranslation();
  const experimental = useExperimental();
  const isLinux = type() === "linux";
  const isWindows = type() === "windows";
  return (
    <Page title={t("speakbreezy.settings.nav.keys")}>
      <Section
        title={t("speakbreezy.settings.keys.modes")}
        aside={t("speakbreezy.settings.keys.modesAside")}
      >
        <ShortcutInput shortcutId="transcribe" {...row} />
        <Row
          off
          lead={<ModeCapsule mode="cmd" />}
          title={t("speakbreezy.settings.keys.cmd")}
          right={
            <>
              <Soon>{t("speakbreezy.settings.soon")}</Soon>
              <KeyCap>{t("speakbreezy.settings.keys.cmdKey")}</KeyCap>
            </>
          }
        />
        <Row
          off
          lead={<ModeCapsule mode="shell" />}
          title={t("speakbreezy.settings.keys.shell")}
          right={
            <>
              <Soon>{t("speakbreezy.settings.soon")}</Soon>
              <KeyCap>{t("speakbreezy.settings.keys.shellKey")}</KeyCap>
            </>
          }
        />
      </Section>
      <Note>{t("speakbreezy.settings.keys.note")}</Note>
      <Section title={t("speakbreezy.settings.keys.pressing")}>
        <ShortcutActivationSetting {...row} />
        <HoldThreshold {...row} />
        {/* Cancel shortcut stays hidden on Linux (upstream: dynamic shortcut instability). */}
        {!isLinux && <ShortcutInput shortcutId="cancel" {...row} />}
      </Section>
      {/* The keys erase and paste only where the focused window can be told. */}
      {isWindows && (
        <>
          <Section
            title={t("speakbreezy.settings.keys.redo")}
            aside={t("speakbreezy.settings.keys.redoAside")}
          >
            <ShortcutInput shortcutId="speakbreezy_undo_and_record" {...row} />
            <ShortcutInput shortcutId="speakbreezy_paste_again" {...row} />
          </Section>
          <Note>{t("speakbreezy.settings.keys.redoNote")}</Note>
        </>
      )}
      <Section title={t("speakbreezy.settings.keys.overlay")}>
        <ShowOverlay {...row} />
      </Section>
      <Section
        title={t("speakbreezy.settings.keys.command")}
        aside={<Soon>{t("speakbreezy.settings.soon")}</Soon>}
      >
        <Pledges>
          <Pledge>{t("speakbreezy.settings.keys.commandMacro")}</Pledge>
          <Pledge>{t("speakbreezy.settings.keys.commandNoMatch")}</Pledge>
          <Pledge>{t("speakbreezy.settings.keys.commandEnter")}</Pledge>
        </Pledges>
        <Row
          off
          title={t("speakbreezy.settings.keys.commandShell")}
          right={<Soon>{t("speakbreezy.settings.soon")}</Soon>}
        />
      </Section>
      <Section title={t("speakbreezy.settings.keys.trouble")}>
        <KeyboardDiagnostic />
        {experimental && <KeyboardImplementationSelector {...row} />}
      </Section>
    </Page>
  );
};

export const MicPage: React.FC = () => {
  const { t } = useTranslation();
  const { audioFeedbackEnabled } = useSettings();
  const experimental = useExperimental();
  return (
    <Page title={t("speakbreezy.settings.nav.mic")}>
      <NoticeBand code="NoMicrophone" />
      <NoticeBand code="MicPermissionDenied" />
      <Section title={t("speakbreezy.settings.mic.mic")}>
        <MicrophoneSelector {...row} />
        <MuteWhileRecording {...row} />
      </Section>
      <Section title={t("speakbreezy.settings.mic.sound")}>
        <AudioFeedback {...row} />
        <OutputDeviceSelector {...row} disabled={!audioFeedbackEnabled} />
        <VolumeSlider disabled={!audioFeedbackEnabled} />
      </Section>
      <Section title={t("speakbreezy.settings.more")}>
        <Details
          title={t("speakbreezy.settings.rarely")}
          summary={t("speakbreezy.settings.mic.more")}
        >
          <ChannelSelector {...row} />
          <VoiceActivityDetection {...row} />
          <LongFormChunking {...row} />
          {experimental && <VadBackendSelector {...row} />}
          {experimental && <LazyStreamClose {...row} />}
          {experimental && <AirPodsMode {...row} />}
        </Details>
      </Section>
    </Page>
  );
};

export const ModelPage: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const experimental = useExperimental();
  const status = useStatus();
  const text = useStatusText(status);
  // Only for Chinese speakers, or anyone who already picked a script (as upstream).
  const speaksChinese =
    (getSetting("spoken_languages") ?? []).some(isChinese) ||
    (getSetting("chinese_script") ?? "as_transcribed") !== "as_transcribed";
  const band =
    status.kind === "noModel" ||
    status.kind === "downloadingUsable" ||
    status.kind === "downloadingUnusable";
  return (
    <Page title={t("speakbreezy.settings.nav.model")}>
      <NoticeBand code="ModelLoadFailed" />
      {band && (
        <Band mark={status.mark} title={text.title}>
          <p>{text.body}</p>
        </Band>
      )}
      <Section title={t("speakbreezy.settings.model.languages")}>
        <PreferredLanguages {...row} />
        {speaksChinese && <ChineseScriptSetting {...row} />}
      </Section>
      <div className="mt-5">
        <ModelSettingsCard />
      </div>
      <div className="mt-5 flex h-[560px] min-h-0 flex-col">
        <ModelsSettings />
      </div>
      <Note>
        {t("speakbreezy.settings.model.shared", { upstream: UPSTREAM_NAME })}
      </Note>
      <Section title={t("speakbreezy.settings.more")}>
        <Details
          title={t("speakbreezy.settings.rarely")}
          summary={t("speakbreezy.settings.model.more")}
        >
          <ModelUnloadTimeoutSetting {...row} />
          {experimental && <AccelerationSelector {...row} />}
          {experimental && <LanguageDetection {...row} />}
        </Details>
      </Section>
    </Page>
  );
};

export const RulesPage: React.FC = () => {
  const { t } = useTranslation();
  return (
    <Page title={t("speakbreezy.settings.nav.rules")}>
      <NoticeBand code="ReplacementsSkipped" />
      <Section
        title={t("speakbreezy.settings.rules.layers")}
        aside={t("speakbreezy.settings.rules.layersAside")}
      >
        <Row
          title={t("speakbreezy.settings.rules.user")}
          description={t("speakbreezy.settings.rules.userPath")}
          right={
            <Button variant="outline" onClick={() => commands.openAppDataDir()}>
              {t("speakbreezy.settings.rules.openFolder")}
            </Button>
          }
        />
        <LearnedList />
        <StandardList />
      </Section>
      <Section title={t("speakbreezy.settings.rules.other")}>
        <FillerWordRemoval {...row} />
        <CustomWords {...row} />
        <BulkAdd />
        <UnfixedList />
      </Section>
    </Page>
  );
};

export const LlmPage: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const enabled = getSetting("post_process_enabled") ?? false;
  const experimental = useExperimental();
  const list = (items: string[], kind: "yes" | "no") => (
    <ul className="mt-1.5">
      {items.map((item) => (
        <li key={item} className="flex gap-2 py-0.5">
          <Mark kind={kind} />
          {item}
        </li>
      ))}
    </ul>
  );
  return (
    <Page title={t("speakbreezy.settings.nav.llm")}>
      <NoticeBand code="LlmCorrectionFailed" />
      <NoticeBand code="PostProcessFailed" />
      <Section>
        <LlmCorrection />
        <div className="grid grid-cols-2 divide-x divide-line">
          <div className="px-3.5 py-3">
            <p className="font-semibold">
              {t("speakbreezy.settings.llm.sends")}
            </p>
            {list(
              [
                t("speakbreezy.settings.llm.sendsText"),
                t("speakbreezy.settings.llm.sendsTerms"),
                t("speakbreezy.settings.llm.sendsPrompt"),
              ],
              "yes",
            )}
          </div>
          <div className="px-3.5 py-3">
            <p className="font-semibold">
              {t("speakbreezy.settings.llm.keeps")}
            </p>
            {list(
              [
                t("speakbreezy.settings.llm.keepsAudio"),
                t("speakbreezy.settings.llm.keepsFiles"),
                t("speakbreezy.settings.llm.keepsTarget"),
              ],
              "no",
            )}
          </div>
        </div>
      </Section>
      <Note>{t("speakbreezy.settings.llm.failNote")}</Note>
      {/* Upstream's post-processing (its own key, prompts and providers) stays
          behind the experimental switch: the text mode key doesn't use it (U-16). */}
      {(experimental || enabled) && (
        <div className="mt-5">
          <Section title={t("speakbreezy.settings.llm.upstreamTitle")}>
            <PostProcessingToggle {...row} />
          </Section>
          {enabled && (
            <div className="mt-3">
              <PostProcessingSettings />
            </div>
          )}
        </div>
      )}
    </Page>
  );
};

export const PastePage: React.FC<GoTo> = ({ onPage }) => {
  const { t } = useTranslation();
  return (
    <Page title={t("speakbreezy.settings.nav.paste")}>
      <Section title={t("speakbreezy.settings.paste.how")}>
        <PasteMethodSetting {...row} />
        <AppendTrailingSpace {...row} />
        <ClipboardHandlingSetting {...row} />
      </Section>
      <Note>{t("speakbreezy.settings.paste.scriptNote")}</Note>
      <Section
        title={t("speakbreezy.settings.paste.promises")}
        aside={t("speakbreezy.settings.paste.promisesAside", {
          n: PROMISES.length,
        })}
      >
        <Pledges>
          {PROMISES.map(([key, detail]) => (
            <Pledge
              key={key}
              detail={
                key === "llm" ? (
                  <>
                    {t("speakbreezy.settings.promise.llmDetail")}{" "}
                    <TextButton onClick={() => onPage("llm")}>
                      {t("speakbreezy.settings.promise.llmLink")}
                    </TextButton>
                  </>
                ) : detail ? (
                  t(`speakbreezy.settings.promise.${detail}`)
                ) : undefined
              }
            >
              {t(`speakbreezy.settings.promise.${key}`)}
            </Pledge>
          ))}
        </Pledges>
      </Section>
      <Section title={t("speakbreezy.settings.more")}>
        <Details
          title={t("speakbreezy.settings.rarely")}
          summary={t("speakbreezy.settings.paste.more")}
        >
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
      </Section>
    </Page>
  );
};

export const AppPage: React.FC = () => {
  const { t } = useTranslation();
  return (
    <Page title={t("speakbreezy.settings.nav.app")}>
      <Section title={t("speakbreezy.settings.app.start")}>
        <AutostartToggle {...row} />
        <StartHidden {...row} />
        <ShowTrayIcon {...row} />
      </Section>
      <div className="mt-5 space-y-5">
        <AboutSettings />
        <SettingsGroup title={t("speakbreezy.settings.app.dev")}>
          <ExperimentalToggle {...row} />
        </SettingsGroup>
      </div>
    </Page>
  );
};
