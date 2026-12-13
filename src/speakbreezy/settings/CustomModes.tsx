// Settings › Custom modes (mocks/custom-modes.html): upstream's post-processing
// prompts as modes, with their key and the LLM they go to.
import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type LLMPrompt } from "@/bindings";
import { ShortcutInput } from "@/components/settings";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Radio } from "@/components/ui/Radio";
import { Textarea } from "@/components/ui/Textarea";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { useSettings } from "@/hooks/useSettings";
import { notify } from "@/stores/noticeStore";
import {
  MODEL,
  NEW_PROMPT,
  SLOT,
  hasSlot,
  saveProblem,
  summaryOf,
  withSlot,
} from "./modeRules";
import { Icon, Mark } from "./marks";
import { Band, Note, Pledge, Pledges, Row, Section } from "./parts";

const KEY = "speakbreezy.settings.custom";
/** Upstream's Anthropic provider holds the key (`speakbreezy::llm::PROVIDER_ID`). */
const PROVIDER_ID = "anthropic";
const row = { descriptionMode: "inline", grouped: true } as const;

/** The `${output}` slot as it reads in the help lines. */
const Slot: React.FC = () => (
  <code className="rounded-sm border border-line-strong bg-card px-1 font-sb-mono text-sb-caption">
    {SLOT}
  </code>
);

/** The fields for one mode, under its row or at the end of the list. */
const ModeEditor: React.FC<{
  name: string;
  prompt: string;
  onSave: (name: string, prompt: string) => Promise<boolean>;
  onClose: () => void;
}> = ({ name: initialName, prompt: initialPrompt, onSave, onClose }) => {
  const { t } = useTranslation();
  const [name, setName] = useState(initialName);
  const [prompt, setPrompt] = useState(initialPrompt);
  const [tried, setTried] = useState(false);
  const [failed, setFailed] = useState(false);
  const promptRef = useRef<HTMLTextAreaElement>(null);
  const problem = saveProblem(name, prompt);

  // Input doesn't forward refs, so the name field is found by its id.
  const focusName = () => document.getElementById("sb-mode-name")?.focus();
  useEffect(() => {
    if (initialName) promptRef.current?.focus();
    else focusName();
  }, [initialName]);

  const save = async () => {
    setTried(true);
    if (problem) {
      if (problem === "noName") focusName();
      return;
    }
    setFailed(!(await onSave(name.trim(), prompt)));
  };

  return (
    <div
      className="border-t border-line bg-background px-3.5 pt-3 pb-3.5"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        }
      }}
    >
      <label
        className="block text-sb-caption text-ink-2"
        htmlFor="sb-mode-name"
      >
        {t(`${KEY}.name`)}
      </label>
      <Input
        id="sb-mode-name"
        className="mt-1 w-full"
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <label
        className="mt-2.5 block text-sb-caption text-ink-2"
        htmlFor="sb-mode-prompt"
      >
        {t(`${KEY}.prompt`)}
      </label>
      <Textarea
        id="sb-mode-prompt"
        ref={promptRef}
        className="mt-1 min-h-[132px] w-full font-sb-mono"
        spellCheck={false}
        value={prompt}
        onChange={(e) => setPrompt(e.target.value)}
      />
      <div className="mt-1.5 flex flex-wrap items-center gap-2 text-sb-caption text-ink-2">
        {hasSlot(prompt) ? (
          <span>
            <Slot /> {t(`${KEY}.slotHelp`)}
          </span>
        ) : (
          <>
            <span className="flex items-center gap-1.5 text-error">
              <Mark kind="fail" />
              {t(`${KEY}.noSlot`)} <Slot />
            </span>
            <Button
              variant="outline"
              onClick={() => {
                setPrompt(withSlot(prompt));
                promptRef.current?.focus();
              }}
            >
              {t(`${KEY}.addSlot`)}
            </Button>
          </>
        )}
        {tried && problem === "noName" && (
          <span className="text-error">{t(`${KEY}.noName`)}</span>
        )}
        {failed && (
          <span className="text-error" role="status">
            {t(`${KEY}.notSaved`)}
          </span>
        )}
      </div>
      <div className="mt-3 flex justify-end gap-2">
        <Button variant="ghost" onClick={onClose}>
          {t(`${KEY}.cancel`)}
        </Button>
        <Button
          variant="primary"
          disabled={problem === "noSlot"}
          onClick={() => void save()}
        >
          {t(`${KEY}.save`)}
        </Button>
      </div>
    </div>
  );
};

type Editing = { kind: "edit"; id: string } | { kind: "add" } | null;
type Removed = {
  mode: LLMPrompt;
  index: number;
  selected: boolean;
  next?: string;
};

/** The page's body under its title. */
export const CustomModes: React.FC<{ onOpenLlm: () => void }> = ({
  onOpenLlm,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating, refreshSettings } =
    useSettings();
  const enabled = getSetting("post_process_enabled") ?? false;
  const modes = getSetting("post_process_prompts") ?? [];
  const selected = getSetting("post_process_selected_prompt_id") ?? null;
  const hasKey =
    (getSetting("post_process_api_keys")?.[PROVIDER_ID] ?? "").trim() !== "";
  const [editing, setEditing] = useState<Editing>(null);
  const [removed, setRemoved] = useState<Removed | null>(null);
  const radios = useRef<(HTMLSpanElement | null)[]>([]);
  const undoing = useRef(false);

  const pick = (id: string) => {
    if (id !== selected) updateSetting("post_process_selected_prompt_id", id);
  };

  const saveEdit = async (id: string, name: string, prompt: string) => {
    const result = await commands.updatePostProcessPrompt(id, name, prompt);
    await refreshSettings();
    if (result.status !== "ok") return false;
    setEditing(null);
    return true;
  };

  const saveNew = async (name: string, prompt: string) => {
    const result = await commands.addPostProcessPrompt(name, prompt);
    await refreshSettings();
    if (result.status !== "ok") return false;
    setEditing(null);
    return true;
  };

  const remove = async (mode: LLMPrompt, index: number) => {
    const wasSelected = mode.id === selected;
    const result = await commands.deletePostProcessPrompt(mode.id);
    if (result.status !== "ok") return;
    await refreshSettings();
    const rest = modes.filter((m) => m.id !== mode.id);
    setRemoved({
      mode,
      index,
      selected: wasSelected,
      next: wasSelected ? rest[0]?.name : undefined,
    });
  };

  const undo = async () => {
    if (!removed || undoing.current) return;
    undoing.current = true;
    const result = await commands.restoreCustomMode(
      removed.index,
      removed.mode,
      removed.selected,
    );
    await refreshSettings();
    undoing.current = false;
    if (result.status !== "ok") {
      notify({ title: t(`${KEY}.notRestored`) });
      return;
    }
    setRemoved(null);
  };

  const onRadioKey = (e: React.KeyboardEvent, index: number) => {
    const step =
      e.key === "ArrowDown" || e.key === "ArrowRight"
        ? 1
        : e.key === "ArrowUp" || e.key === "ArrowLeft"
          ? -1
          : 0;
    if (e.key === " " || e.key === "Enter") {
      e.preventDefault();
      pick(modes[index].id);
    } else if (step) {
      e.preventDefault();
      const next = (index + step + modes.length) % modes.length;
      pick(modes[next].id);
      radios.current[next]?.focus();
    }
  };

  const open = editing !== null;
  const last = modes.length <= 1;

  return (
    <>
      <p className="-mt-2 mb-4 max-w-[560px] text-ink-2">
        {t(`${KEY}.lead`)}{" "}
        <b className="font-semibold text-text">{t(`${KEY}.leadBold`)}</b>
      </p>
      {!hasKey && (
        <Band
          mark="warn"
          title={t(`${KEY}.noKeyTitle`)}
          action={
            <Button variant="outline" onClick={onOpenLlm}>
              {t(`${KEY}.openLlm`)}
            </Button>
          }
        >
          <p>{t(`${KEY}.noKeyBody`)}</p>
        </Band>
      )}
      <Section>
        <ToggleSwitch
          checked={enabled}
          onChange={(on) => updateSetting("post_process_enabled", on)}
          isUpdating={isUpdating("post_process_enabled")}
          label={t(`${KEY}.keyOn`)}
          description={t(`${KEY}.keyOnDetail`)}
          {...row}
        />
        {enabled && (
          <ShortcutInput shortcutId="transcribe_with_post_process" {...row} />
        )}
        <Row
          title={t(`${KEY}.llm`)}
          description={t(`${KEY}.llmDetail`)}
          right={<span>{`Anthropic・${MODEL}`}</span>}
        />
      </Section>

      <section className="mt-5">
        <div className="mb-1.5 flex items-center gap-3">
          <h2 className="flex flex-1 items-center gap-2 text-sb-body font-semibold">
            {t(`${KEY}.modes`)}
            <span className="text-sb-caption font-normal text-ink-2">
              {t(`${KEY}.count`, { n: modes.length })}
            </span>
          </h2>
          <Button
            variant="outline"
            disabled={open}
            onClick={() => {
              setRemoved(null);
              setEditing({ kind: "add" });
            }}
          >
            <Icon name="plus" />
            {t(`${KEY}.add`)}
          </Button>
        </div>
        <div className="rounded-ctl border border-card-line bg-card">
          <div role="radiogroup" aria-label={t(`${KEY}.selected`)}>
            {modes.map((mode, index) => {
              const on = mode.id === selected;
              const isEditing =
                editing?.kind === "edit" && editing.id === mode.id;
              return (
                <React.Fragment key={mode.id}>
                  <div
                    className={`grid grid-cols-[1fr_auto] items-start gap-3 px-3.5 py-2.5 ${
                      index > 0 ? "border-t border-line" : ""
                    }`}
                  >
                    <div className="min-w-0">
                      <span
                        ref={(el) => {
                          radios.current[index] = el;
                        }}
                        role="radio"
                        aria-checked={on}
                        tabIndex={on || (!selected && index === 0) ? 0 : -1}
                        onClick={() => pick(mode.id)}
                        onKeyDown={(e) => onRadioKey(e, index)}
                        className="group flex cursor-pointer items-start gap-3 rounded-sm focus:outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
                      >
                        <Radio checked={on} />
                        <span className="font-semibold group-hover:underline group-hover:underline-offset-2">
                          {mode.name}
                          {on && (
                            <span className="ms-2 text-sb-caption font-normal text-ink-2">
                              {t(`${KEY}.current`)}
                            </span>
                          )}
                        </span>
                      </span>
                      <p className="ms-8 mt-0.5 truncate text-sb-caption text-ink-2">
                        {summaryOf(mode.prompt)}
                      </p>
                      {!hasSlot(mode.prompt) && (
                        <p className="ms-8 mt-1 flex items-start gap-1.5 text-sb-caption text-error">
                          <Mark kind="warn" />
                          {t(`${KEY}.rowNoSlot`)}
                        </p>
                      )}
                    </div>
                    <div
                      className={`flex gap-1 ${isEditing ? "invisible" : ""}`}
                    >
                      <Button
                        variant="ghost"
                        disabled={open}
                        onClick={() => {
                          setRemoved(null);
                          setEditing({ kind: "edit", id: mode.id });
                        }}
                      >
                        {t(`${KEY}.edit`)}
                      </Button>
                      <Button
                        variant="ghost"
                        className="w-8 !px-0"
                        disabled={open || last}
                        title={last ? t(`${KEY}.lastOne`) : undefined}
                        aria-label={t(`${KEY}.remove`, { name: mode.name })}
                        onClick={() => void remove(mode, index)}
                      >
                        <Icon name="trash" />
                      </Button>
                    </div>
                  </div>
                  {isEditing && (
                    <ModeEditor
                      name={mode.name}
                      prompt={mode.prompt}
                      onSave={(name, prompt) => saveEdit(mode.id, name, prompt)}
                      onClose={() => setEditing(null)}
                    />
                  )}
                </React.Fragment>
              );
            })}
          </div>
          {editing?.kind === "add" && (
            <ModeEditor
              name=""
              prompt={NEW_PROMPT}
              onSave={saveNew}
              onClose={() => setEditing(null)}
            />
          )}
          {removed && (
            <div
              role="status"
              className="flex items-center gap-3 border-t border-line bg-background px-3.5 py-2 text-sb-caption"
            >
              <span className="flex-1">
                {removed.next
                  ? t(`${KEY}.removedSwitched`, {
                      name: removed.mode.name,
                      next: removed.next,
                    })
                  : t(`${KEY}.removed`, { name: removed.mode.name })}
              </span>
              <Button variant="outline" onClick={() => void undo()}>
                {t(`${KEY}.undo`)}
              </Button>
            </div>
          )}
          {!enabled && (
            <p className="border-t border-line px-3.5 py-2 text-sb-caption text-ink-2">
              {t(`${KEY}.offNote`)}
            </p>
          )}
        </div>
      </section>
      <Note>{t(`${KEY}.trayNote`)}</Note>

      <Section title={t(`${KEY}.sends`)}>
        <div className="grid grid-cols-2 divide-x divide-line">
          <div className="px-3.5 py-3">
            <p className="font-semibold">{t(`${KEY}.sendsYes`)}</p>
            <ul className="mt-1.5">
              {[t(`${KEY}.sendsText`), t(`${KEY}.sendsPrompt`)].map((item) => (
                <li key={item} className="flex gap-2 py-0.5">
                  <Mark kind="yes" />
                  {item}
                </li>
              ))}
            </ul>
          </div>
          <div className="px-3.5 py-3">
            <p className="font-semibold">{t(`${KEY}.sendsNo`)}</p>
            <ul className="mt-1.5">
              {[
                t(`${KEY}.keepsAudio`),
                t(`${KEY}.keepsFiles`),
                t(`${KEY}.keepsTerms`),
              ].map((item) => (
                <li key={item} className="flex gap-2 py-0.5">
                  <Mark kind="no" />
                  {item}
                </li>
              ))}
            </ul>
          </div>
        </div>
        <Pledges>
          <Pledge detail={t(`${KEY}.enterDetail`)}>{t(`${KEY}.enter`)}</Pledge>
        </Pledges>
      </Section>
      <Note>{t(`${KEY}.failNote`)}</Note>
    </>
  );
};
