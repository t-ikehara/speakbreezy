// First-run setup (mocks/settings-v3.html): microphone, model, key, try it,
// and pinning the tray icon. When no model is usable, models download from
// the first screen on, and the line at the bottom shows how far they've got.
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ChineseScript } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { formatKeyCombination, type OSType } from "@/lib/utils/keyboard";
import {
  isChinese,
  suggestedLanguages,
  suggestedScript,
  type ChineseScriptChoice,
} from "@/lib/utils/languageSuggestions";
import { Button } from "@/components/ui/Button";
import { Switch } from "@/components/ui/Switch";
import { MicrophoneSelector, ShortcutInput } from "@/components/settings";
import { Permissions } from "@/components/onboarding/screens/Permissions";
import { usePermissions } from "@/components/onboarding/usePermissions";
import { useTryEngine } from "@/components/onboarding/useTryEngine";
import {
  clearOnboardingProgress,
  useOnboardingStore,
  type OnboardingStep,
} from "@/components/onboarding/onboardingStore";
import { BrandMark } from "../BrandMark";
import { GenreChecks } from "../standard/GenreChecks";
import { Icon, KeyCap, Mark, ModeChip } from "../settings/marks";
import { Band, Pledge, Pledges, Row, Section } from "../settings/parts";
import { useSetupModels, type SetupModel } from "./setupModels";
import { useSetupStore, type SetupStep, SETUP_STEPS } from "./setupStore";

interface SetupFlowProps {
  /** Debug preview: no downloads or setting writes. */
  preview?: boolean;
  /** The upstream step a preview asks for (Debug › Onboarding preview). */
  previewStep?: OnboardingStep;
  /** Called after the last screen, to show Settings. */
  onComplete: () => void;
}

type Models = ReturnType<typeof useSetupModels>;

// The backend's chinese_script values, as upstream's Welcome saves them.
const SCRIPT_SETTING: Record<ChineseScriptChoice, ChineseScript> = {
  "zh-Hans": "simplified",
  "zh-Hant": "traditional_tw",
  "zh-HK": "traditional_hk",
};

const FROM_UPSTREAM: Record<OnboardingStep, SetupStep> = {
  welcome: "mic",
  permissions: "mic",
  model: "model",
  demo: "key",
  try: "try",
  done: "taskbar",
};

/** In a preview, setting rows can be seen but not used. */
const Inert: React.FC<{ on: boolean; children: React.ReactNode }> = ({
  on,
  children,
}) => (on ? <div {...{ inert: "" }}>{children}</div> : <>{children}</>);

/* ---------- the frame every screen shares ---------- */

const Steps: React.FC<{ step: SetupStep }> = ({ step }) => {
  const { t } = useTranslation();
  const at = SETUP_STEPS.indexOf(step);
  return (
    <ol className="mt-2 mb-6 flex gap-1 text-sb-caption">
      {SETUP_STEPS.map((s, i) => (
        <li
          key={s}
          aria-current={i === at ? "step" : undefined}
          className={`flex flex-1 items-center gap-1.5 whitespace-nowrap ${
            i === at
              ? "border-t-4 border-accent pt-1.5 font-semibold"
              : i < at
                ? "border-t-2 border-text pt-2"
                : "border-t-2 border-line-strong pt-2 text-ink-2"
          }`}
        >
          {i < at ? <Mark kind="ok" /> : <span>{i + 1}</span>}
          {t(`speakbreezy.setup.steps.${s}`)}
        </li>
      ))}
    </ol>
  );
};

const Screen: React.FC<{
  step: SetupStep;
  title: React.ReactNode;
  sub: React.ReactNode;
  children?: React.ReactNode;
  below: React.ReactNode;
  actions: React.ReactNode;
}> = ({ step, title, sub, children, below, actions }) => (
  <div
    data-onboarding
    className="flex h-screen select-none flex-col bg-background px-10 pt-2 pb-6 font-sb text-sb-body text-text"
  >
    <Steps step={step} />
    <h1 className="mb-2 font-sb-display text-sb-title font-semibold">
      {title}
    </h1>
    <p className="mb-5 max-w-[580px] text-ink-2">{sub}</p>
    <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
    <div className="mt-4 flex items-center gap-3">
      <div className="min-w-0 flex-1 text-sb-caption text-ink-2">{below}</div>
      {actions}
    </div>
  </div>
);

/** A thin progress bar in ink. */
const Bar: React.FC<{ done: number; total: number; wide?: boolean }> = ({
  done,
  total,
  wide,
}) => {
  const percent = total > 0 ? Math.min(100, (done / total) * 100) : 0;
  return (
    <div
      role="progressbar"
      aria-valuenow={Math.round(percent)}
      aria-valuemin={0}
      aria-valuemax={100}
      className={`h-1 overflow-hidden rounded-full bg-line-strong ${wide ? "" : "max-w-80"}`}
    >
      <div
        className="h-full rounded-full bg-text"
        style={{ width: `${percent}%` }}
      />
    </div>
  );
};

const Line: React.FC<{ mark: "ok" | "busy" | "fail"; children: string }> = ({
  mark,
  children,
}) => (
  <p className="flex items-center gap-2 text-text">
    <Mark kind={mark} />
    {children}
  </p>
);

/** The line at the bottom: the model in use, or the downloads behind the screens. */
const Background: React.FC<{ models: Models }> = ({ models }) => {
  const { t } = useTranslation();
  const { standard, standIn: small } = models;
  if (models.view === "have" && models.usingName) {
    return (
      <Line mark="ok">
        {t("speakbreezy.setup.bg.using", { name: models.usingName })}
      </Line>
    );
  }
  if (!standard) return null;
  if (standard.state === "ready") {
    return (
      <Line mark="ok">
        {t("speakbreezy.setup.bg.ready", { name: standard.name })}
      </Line>
    );
  }
  if (standard.state === "failed") {
    return <Line mark="fail">{t("speakbreezy.setup.bg.stopped")}</Line>;
  }
  const smallLine =
    small?.state === "downloading"
      ? t("speakbreezy.setup.bg.small", {
          name: small.name,
          done: small.doneMb,
          total: small.totalMb,
        })
      : small?.state === "ready"
        ? t("speakbreezy.setup.bg.smallReady", { name: small.name })
        : "";
  return (
    <div>
      <p className="mb-1.5 flex items-center gap-2 text-text">
        <Mark kind="busy" />
        {t("speakbreezy.setup.bg.preparing")} {smallLine}{" "}
        {t("speakbreezy.setup.bg.standard", {
          done: standard.doneMb,
          total: standard.totalMb,
        })}
      </p>
      <Bar done={standard.doneMb} total={standard.totalMb} />
    </div>
  );
};

const NextButton: React.FC<{
  onClick: () => void;
  disabled?: boolean;
  label?: string;
}> = ({ onClick, disabled, label }) => {
  const { t } = useTranslation();
  return (
    <Button
      variant="primary"
      className="min-w-22"
      disabled={disabled}
      onClick={onClick}
    >
      {label ?? t("speakbreezy.setup.next")}
    </Button>
  );
};

const BackButton: React.FC<{ onClick: () => void }> = ({ onClick }) => {
  const { t } = useTranslation();
  return (
    <Button variant="outline" onClick={onClick}>
      {t("speakbreezy.setup.back")}
    </Button>
  );
};

/* ---------- screens ---------- */

const MicScreen: React.FC<{
  models: Models;
  preview: boolean;
  onNext: () => void;
}> = ({ models, preview, onNext }) => {
  const { t } = useTranslation();
  const { audioDevices, refreshAudioDevices } = useSettings();
  const osType = useOsType();
  const [listed, setListed] = useState(false);
  const [denied, setDenied] = useState(false);
  useEffect(() => {
    refreshAudioDevices().finally(() => setListed(true));
    if (osType !== "windows") return;
    // Checked again on return from Windows Settings.
    const check = () =>
      commands
        .getWindowsMicrophonePermissionStatus()
        .then((s) =>
          setDenied(
            s.supported &&
              (s.overall_access === "denied" ||
                s.desktop_app_access === "denied"),
          ),
        )
        .catch(console.error);
    check();
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  }, [osType]);
  const noMic =
    listed && audioDevices.filter((d) => d.index !== "default").length === 0;
  const blocked = noMic || denied;
  return (
    <Screen
      step="mic"
      title={t("speakbreezy.setup.mic.title")}
      sub={t("speakbreezy.setup.mic.sub")}
      below={<Background models={models} />}
      actions={
        <>
          {blocked && (
            <Button variant="ghost" onClick={onNext}>
              {t("speakbreezy.setup.later")}
            </Button>
          )}
          <NextButton disabled={blocked} onClick={onNext} />
        </>
      }
    >
      {denied && (
        <Band
          mark="fail"
          title={t("speakbreezy.setup.mic.deniedTitle")}
          action={
            <Button
              variant="outline"
              onClick={() => commands.openMicrophonePrivacySettings()}
            >
              <Icon name="open" />
              {t("speakbreezy.setup.mic.openSettings")}
            </Button>
          }
        >
          <p>{t("speakbreezy.setup.mic.deniedBody")}</p>
        </Band>
      )}
      {noMic && (
        <Band
          mark="fail"
          title={t("speakbreezy.setup.mic.noMicTitle")}
          action={
            <Button variant="outline" onClick={() => refreshAudioDevices()}>
              {t("speakbreezy.setup.mic.search")}
            </Button>
          }
        >
          <p>{t("speakbreezy.setup.mic.noMicBody")}</p>
        </Band>
      )}
      <Inert on={preview}>
        <Section>
          <MicrophoneSelector descriptionMode="inline" grouped />
        </Section>
      </Inert>
      <Section title={t("speakbreezy.setup.mic.first")}>
        <Pledges>
          <Pledge detail={t("speakbreezy.setup.mic.localDetail")}>
            {t("speakbreezy.setup.mic.local")}
          </Pledge>
          <Pledge detail={t("speakbreezy.setup.mic.enterDetail")}>
            {t("speakbreezy.setup.mic.enter")}
          </Pledge>
        </Pledges>
        <Row
          title={t("speakbreezy.setup.mic.llm")}
          description={t("speakbreezy.setup.mic.llmDetail")}
        />
      </Section>
    </Screen>
  );
};

const ModelRow: React.FC<{
  model: SetupModel;
  tag: string;
  note?: string;
}> = ({ model, tag, note }) => {
  const { t } = useTranslation();
  const mark =
    model.state === "ready" ? "ok" : model.state === "failed" ? "fail" : "busy";
  return (
    <div className="px-3.5 py-3">
      <div className="flex items-center gap-2.5">
        <Mark kind={mark} />
        <span className="flex-1 font-semibold">{model.name}</span>
        <span className="inline-flex h-6 items-center rounded-ctl border border-line-strong bg-ctl px-2 text-sb-caption">
          {tag}
        </span>
      </div>
      <p className="ms-6.5 mt-1 flex flex-wrap gap-x-3.5 text-sb-caption text-ink-2">
        <span>
          {model.state === "ready"
            ? t("speakbreezy.setup.model.ready")
            : model.state === "failed"
              ? t("speakbreezy.setup.model.stopped")
              : t("speakbreezy.setup.model.progress", {
                  done: model.doneMb,
                  total: model.totalMb,
                })}
        </span>
        {note && <span>{note}</span>}
      </p>
      {(model.state === "downloading" || model.state === "checking") && (
        <div className="ms-6.5 mt-2">
          <Bar done={model.doneMb} total={model.totalMb} wide />
        </div>
      )}
    </div>
  );
};

const ModelScreen: React.FC<{
  models: Models;
  preview: boolean;
  onBack: () => void;
  onNext: () => void;
}> = ({ models, preview, onBack, onNext }) => {
  const { t } = useTranslation();
  const { standard, standIn: small } = models;
  const have = models.view === "have";
  const failed = [standard, small].some((m) => m?.state === "failed");
  const title = have
    ? t("speakbreezy.setup.model.haveTitle")
    : models.view === "small"
      ? t("speakbreezy.setup.model.title")
      : models.view === "standIn"
        ? t("speakbreezy.setup.model.standInTitle")
        : t("speakbreezy.setup.model.oneTitle");
  const sub = have
    ? t("speakbreezy.setup.model.haveSub", { name: models.usingName })
    : models.view === "small"
      ? t("speakbreezy.setup.model.sub")
      : models.view === "standIn"
        ? t("speakbreezy.setup.model.standInSub", {
            name: small?.name,
            standard: standard?.name,
          })
        : t("speakbreezy.setup.model.oneSub");
  return (
    <Screen
      step="model"
      title={title}
      sub={sub}
      below={
        have ? (
          <Background models={models} />
        ) : (
          <p className="flex items-center gap-2">
            <Icon name="chevronRight" size={12} />
            {models.usable
              ? t("speakbreezy.setup.model.canTry")
              : t("speakbreezy.setup.model.noWait")}
          </p>
        )
      }
      actions={
        <>
          <BackButton onClick={onBack} />
          <NextButton onClick={onNext} />
        </>
      }
    >
      {failed && (
        <Band
          mark="fail"
          title={t("speakbreezy.setup.model.failedTitle")}
          action={
            <Button variant="outline" onClick={models.retry}>
              {t("speakbreezy.setup.model.retry")}
            </Button>
          }
        >
          <p>{t("speakbreezy.setup.model.failedBody")}</p>
        </Band>
      )}
      {!have && (
        <Section>
          {small && (
            <ModelRow
              model={small}
              tag={t("speakbreezy.setup.model.smallTag")}
            />
          )}
          {standard && (
            <ModelRow
              model={standard}
              tag={t("speakbreezy.setup.model.standardTag")}
              note={t("speakbreezy.setup.model.standardNote")}
            />
          )}
        </Section>
      )}
      <p className="mx-0.5 mt-2 text-sb-caption text-ink-2">
        {t("speakbreezy.setup.model.others")}
      </p>
      <GenreChecks preview={preview} />
    </Screen>
  );
};

const KeyScreen: React.FC<{
  models: Models;
  preview: boolean;
  onBack: () => void;
  onNext: () => void;
}> = ({ models, preview, onBack, onNext }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const binding = getSetting("bindings")?.transcribe?.current_binding ?? "";
  // Changing the key needs the shortcut handler running (upstream's Demo did this).
  useEffect(() => {
    if (preview) return;
    commands.initializeShortcuts().catch(console.error);
  }, [preview]);
  return (
    <Screen
      step="key"
      title={
        <span className="inline-flex flex-wrap items-center gap-2">
          {t("speakbreezy.setup.key.title")}
          <KeyCap>{formatKeyCombination(binding, osType)}</KeyCap>
          {t("speakbreezy.setup.key.titleAfter")}
        </span>
      }
      sub={t("speakbreezy.setup.key.sub")}
      below={<Background models={models} />}
      actions={
        <>
          <BackButton onClick={onBack} />
          <NextButton onClick={onNext} />
        </>
      }
    >
      <Inert on={preview}>
        <Section>
          <ShortcutInput
            shortcutId="transcribe"
            descriptionMode="inline"
            grouped
          />
        </Section>
      </Inert>
      <p className="mx-0.5 mt-2 text-sb-caption text-ink-2">
        {t("speakbreezy.setup.key.later")}
      </p>
    </Screen>
  );
};

/** The box to speak into; mounted once a model is usable, so it takes focus then. */
const TryBox: React.FC<{ os: OSType }> = ({ os }) => {
  const { t } = useTranslation();
  const engine = useTryEngine({ os });
  const status =
    engine.phase === "listening"
      ? t("speakbreezy.setup.try.listening")
      : engine.phase === "typing"
        ? t("speakbreezy.setup.try.typing")
        : engine.result.kind === "silent"
          ? t("speakbreezy.setup.try.silent")
          : engine.result.kind === "noWords"
            ? t("speakbreezy.setup.try.noWords")
            : engine.result.kind === "nothingTyped"
              ? t("speakbreezy.setup.try.outside")
              : null;
  return (
    <div className="rounded-ctl border border-line-strong border-b-2 bg-ctl focus-within:border-b-accent">
      <p className="flex items-center gap-2.5 px-3.5 pt-3 text-sb-caption text-ink-2">
        <ModeChip mode="text" />
        {status ?? t("speakbreezy.setup.try.hint")}
      </p>
      <textarea
        ref={engine.field}
        aria-label={t("speakbreezy.setup.try.field")}
        className="block min-h-24 w-full resize-none bg-transparent px-3.5 pt-1.5 pb-3 focus:outline-none"
      />
    </div>
  );
};

const TryScreen: React.FC<{
  models: Models;
  onBack: () => void;
  onNext: () => void;
}> = ({ models, onBack, onNext }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const binding = getSetting("bindings")?.transcribe?.current_binding ?? "";
  const ready = models.usable;
  const small = models.standIn;
  return (
    <Screen
      step="try"
      title={
        <span className="inline-flex flex-wrap items-center gap-2">
          <KeyCap>{formatKeyCombination(binding, osType)}</KeyCap>
          {t("speakbreezy.setup.try.title")}
        </span>
      }
      sub={
        ready ? t("speakbreezy.setup.try.sub") : t("speakbreezy.setup.try.wait")
      }
      below={<Background models={models} />}
      actions={
        <>
          <BackButton onClick={onBack} />
          {ready ? (
            <NextButton onClick={onNext} />
          ) : (
            <Button variant="outline" onClick={onNext}>
              {t("speakbreezy.setup.try.skip")}
            </Button>
          )}
        </>
      }
    >
      {!ready && small && small.state !== "ready" && (
        <Section>
          <ModelRow model={small} tag={t("speakbreezy.setup.model.smallTag")} />
        </Section>
      )}
      <div className={ready ? "" : "mt-3"}>
        {ready ? (
          <TryBox os={osType} />
        ) : (
          <div className="flex min-h-24 items-center justify-center rounded-ctl border border-dashed border-line-strong text-ink-3">
            {t("speakbreezy.setup.try.notYet")}
          </div>
        )}
      </div>
      <p className="mx-0.5 mt-2 text-sb-caption text-ink-2">
        {t("speakbreezy.setup.try.note")}
      </p>
    </Screen>
  );
};

/** The "^" overflow and the taskbar, with the icon being dragged out. */
const TaskbarPicture: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div
      role="img"
      aria-label={t("speakbreezy.setup.taskbar.picture")}
      className="relative h-33 w-67 shrink-0 overflow-hidden rounded-win border border-line-strong bg-sel"
    >
      <div className="absolute end-30 bottom-11.5 grid grid-cols-3 gap-2.5 rounded-win border border-line-strong bg-fly p-2.5">
        <span className="size-4 rounded-sm border border-line-strong" />
        <span className="rounded-sm outline-2 outline-offset-2 outline-text">
          <BrandMark width={16} height={16} />
        </span>
        <span className="size-4 rounded-sm border border-line-strong" />
      </div>
      <svg
        className="absolute end-16 bottom-5.5"
        width="64"
        height="40"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d="M6 6c4 16 16 24 40 24M40 24l7 6-7 6" strokeDasharray="3 4" />
      </svg>
      <div className="absolute inset-x-0 bottom-0 flex h-9 items-center justify-end gap-3 border-t border-card-line bg-card px-3">
        <Icon name="chevronDown" size={12} />
        <span className="size-5 rounded-sm border border-dashed border-text" />
        <span className="size-4 rounded-sm border border-line-strong" />
        <span className="size-4 rounded-sm border border-line-strong" />
      </div>
    </div>
  );
};

const TaskbarScreen: React.FC<{
  models: Models;
  atLogin: boolean;
  onAtLogin: (on: boolean) => void;
  onBack: () => void;
  onDone: () => void;
}> = ({ models, atLogin, onAtLogin, onBack, onDone }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  // LLM correction sends nothing until the Anthropic key is set.
  const hasLlmKey =
    (getSetting("post_process_api_keys")?.anthropic ?? "").trim() !== "";
  return (
    <Screen
      step="taskbar"
      title={t("speakbreezy.setup.taskbar.title")}
      sub={t("speakbreezy.setup.taskbar.sub")}
      below={<Background models={models} />}
      actions={
        <>
          <BackButton onClick={onBack} />
          <NextButton onClick={onDone} label={t("speakbreezy.setup.done")} />
        </>
      }
    >
      <div className="mb-5 flex items-center gap-6">
        <TaskbarPicture />
        <ol className="flex-1 list-decimal space-y-1 ps-5">
          <li>{t("speakbreezy.setup.taskbar.step1")}</li>
          <li>{t("speakbreezy.setup.taskbar.step2")}</li>
        </ol>
      </div>
      <Section>
        <Row
          title={t("speakbreezy.setup.taskbar.windows")}
          description={t("speakbreezy.setup.taskbar.windowsPath")}
        />
        <Row
          title={t("speakbreezy.setup.taskbar.atLogin")}
          right={
            <Switch
              checked={atLogin}
              onChange={onAtLogin}
              ariaLabel={t("speakbreezy.setup.taskbar.atLogin")}
            />
          }
        />
        {!hasLlmKey && (
          <Row
            title={t("speakbreezy.setup.taskbar.llm")}
            description={t("speakbreezy.setup.taskbar.llmDetail")}
          />
        )}
      </Section>
    </Screen>
  );
};

/* ---------- the flow ---------- */

/** First-run setup. Progress persists, so a relaunch resumes. */
export const SetupFlow: React.FC<SetupFlowProps> = ({
  preview = false,
  previewStep,
  onComplete,
}) => {
  const store = useSetupStore();
  const { settings, updateSetting } = useSettings();
  const osType = useOsType();
  const permissions = usePermissions(preview);
  const models = useSetupModels(preview);

  // Before first paint so a preview never shows the saved step. Upstream's
  // store carries the preview flag that useTryEngine reads.
  useLayoutEffect(() => {
    store.reset(preview);
    useOnboardingStore.getState().reset(preview);
    if (preview && previewStep) store.set({ step: FROM_UPSTREAM[previewStep] });
    return () => {
      if (preview) {
        store.reset(false);
        useOnboardingStore.getState().reset(false);
      }
    };
    // Once per mount.
  }, []);

  // Try it teaches hold and tap, which only hold_or_toggle supports.
  const activationSet = useRef(false);
  const activation = settings?.shortcut_activation;
  useEffect(() => {
    if (preview || !activation || activationSet.current) return;
    activationSet.current = true;
    if (activation !== "hold_or_toggle")
      updateSetting("shortcut_activation", "hold_or_toggle");
  }, [preview, activation]);

  if (!permissions.checked) return null;

  // macOS asks for its permissions first. On Windows the microphone screen
  // handles a denied microphone itself.
  if (
    osType === "macos" &&
    store.step === "mic" &&
    permissions.needed &&
    !store.permissionsDone
  ) {
    return (
      <Permissions
        permissions={permissions}
        progress={{ index: 0, count: SETUP_STEPS.length + 1 }}
        onBack={() => {}}
        onContinue={() => store.set({ permissionsDone: true })}
      />
    );
  }

  const go = (step: SetupStep) => store.set({ step });
  const at = SETUP_STEPS.indexOf(store.step);
  const next = () => go(SETUP_STEPS[Math.min(at + 1, SETUP_STEPS.length - 1)]);
  const back = () => go(SETUP_STEPS[Math.max(at - 1, 0)]);

  const finish = async () => {
    if (!preview) {
      const spoken = settings?.spoken_languages ?? [];
      if (!spoken.length) {
        const languages = suggestedLanguages();
        await updateSetting("spoken_languages", languages);
        if (languages.some(isChinese))
          await updateSetting(
            "chinese_script",
            SCRIPT_SETTING[suggestedScript()],
          );
      }
      await updateSetting("autostart_enabled", store.atLogin);
      await commands.completeOnboarding();
    }
    onComplete();
    if (!preview) {
      store.clear();
      // Try it's lessons, kept by upstream's store.
      clearOnboardingProgress();
    }
  };

  switch (store.step) {
    case "mic":
      return <MicScreen models={models} preview={preview} onNext={next} />;
    case "model":
      return (
        <ModelScreen
          models={models}
          preview={preview}
          onBack={back}
          onNext={next}
        />
      );
    case "key":
      return (
        <KeyScreen
          models={models}
          preview={preview}
          onBack={back}
          onNext={next}
        />
      );
    case "try":
      return <TryScreen models={models} onBack={back} onNext={next} />;
    case "taskbar":
      return (
        <TaskbarScreen
          models={models}
          atLogin={store.atLogin}
          onAtLogin={(atLogin) => store.set({ atLogin })}
          onBack={back}
          onDone={finish}
        />
      );
  }
};
