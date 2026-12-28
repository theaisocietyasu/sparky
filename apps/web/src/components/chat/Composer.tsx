import { ArrowUp, FileText, Paperclip, Square, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type DragEvent, type FormEvent, type KeyboardEvent, useEffect, useRef } from "react";
import { spring, useStill } from "../../app/motion";
import { ACCEPT } from "../../chat/files";

/** How tall the message box grows before it scrolls. */
const MAX_HEIGHT_PX = 200;

/** The message box: grows with its text, sends on Enter, takes files, and offers Stop while a turn runs. */
const Composer = ({
  value,
  onChange,
  onSend,
  onStop,
  busy,
  files,
  fileError,
  onAttach,
  onRemoveFile,
}: {
  value: string;
  onChange: (text: string) => void;
  onSend: () => void;
  onStop: () => void;
  busy: boolean;
  files: File[];
  /** Why the last file was refused. */
  fileError: string | null;
  onAttach: (files: File[]) => void;
  onRemoveFile: (index: number) => void;
}) => {
  const canSend = Boolean(value.trim()) || files.length > 0;

  const onSubmit = (event: FormEvent) => {
    event.preventDefault();
    onSend();
  };

  const onDrop = (event: DragEvent) => {
    if (event.dataTransfer.files.length === 0) return;
    event.preventDefault();
    onAttach([...event.dataTransfer.files]);
  };

  return (
    <>
      <form
        onSubmit={onSubmit}
        onDragOver={(event) => event.preventDefault()}
        onDrop={onDrop}
        className="glass rounded-[1.75rem] p-2 transition-[box-shadow,border-color] duration-300 focus-within:border-accent/30 focus-within:shadow-[0_0_0_4px_rgb(120_28_53/0.10),0_18px_48px_-16px_rgb(120_28_53/0.35)]"
      >
        <AttachedFiles files={files} onRemove={onRemoveFile} />
        <div className="flex items-end gap-1">
          <AttachButton onAttach={onAttach} />
          <MessageBox value={value} onChange={onChange} onSend={onSend} />
          <SendOrStop busy={busy} canSend={canSend} onStop={onStop} />
        </div>
      </form>
      {fileError && (
        <p role="alert" className="mt-2 px-4 text-sm text-bad">
          {fileError}
        </p>
      )}
    </>
  );
};

const AttachedFiles = ({ files, onRemove }: { files: File[]; onRemove: (index: number) => void }) =>
  files.length > 0 && (
    <ul aria-label="Attached files" className="flex flex-wrap gap-2 px-2 pb-2 pt-1">
      {files.map((file, index) => (
        <li key={`${file.name}-${index}`} className="flex h-8 max-w-full items-center gap-1.5 rounded-lg bg-sunk pl-2.5 pr-1 text-sm">
          <FileText className="size-4 shrink-0 text-dim" />
          <span className="truncate">{file.name}</span>
          <button
            type="button"
            onClick={() => onRemove(index)}
            aria-label={`Remove ${file.name}`}
            className="grid size-6 shrink-0 place-items-center rounded-md text-dim hover:bg-edge hover:text-fg"
          >
            <X className="size-3.5" />
          </button>
        </li>
      ))}
    </ul>
  );

const AttachButton = ({ onAttach }: { onAttach: (files: File[]) => void }) => {
  const picker = useRef<HTMLInputElement>(null);
  return (
    <>
      <input
        ref={picker}
        type="file"
        multiple
        accept={ACCEPT}
        aria-label="Attach files"
        className="hidden"
        onChange={(event) => {
          onAttach([...(event.target.files ?? [])]);
          event.target.value = "";
        }}
      />
      <button
        type="button"
        onClick={() => picker.current?.click()}
        aria-label="Attach a file"
        className="grid size-10 shrink-0 place-items-center rounded-full text-dim hover:bg-sunk hover:text-fg"
      >
        <Paperclip className="size-5" />
      </button>
    </>
  );
};

const MessageBox = ({ value, onChange, onSend }: { value: string; onChange: (text: string) => void; onSend: () => void }) => {
  const box = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    if (!box.current) return;
    // grow with the text. height has to go back to auto first, because scrollHeight never gets
    // smaller than the current height, so the box would grow and never shrink.
    const { style } = box.current;
    style.height = "auto";
    style.height = `${Math.min(box.current.scrollHeight, MAX_HEIGHT_PX)}px`;
  }, [value]);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    // isComposing = typing japanese or chinese, where enter picks a word. without this check,
    // picking a word would send the message.
    if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
    event.preventDefault();
    onSend();
  };

  return (
    <>
      <label htmlFor="message" className="sr-only">
        Message
      </label>
      <textarea
        id="message"
        ref={box}
        rows={1}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={onKeyDown}
        placeholder="Ask Sparky anything about ASU"
        autoComplete="off"
        autoFocus
        className="max-h-[200px] min-h-10 flex-1 resize-none bg-transparent py-2 text-[15px] leading-6 outline-none placeholder:text-dim"
      />
    </>
  );
};

/** One round button that turns from Send into Stop while a turn runs. */
const SendOrStop = ({ busy, canSend, onStop }: { busy: boolean; canSend: boolean; onStop: () => void }) => {
  const still = useStill();
  const spun = (rotate: number) => ({ scale: 0.6, opacity: 0, rotate });
  return (
    <AnimatePresence initial={false} mode="popLayout">
      {busy ? (
        <motion.button
          key="stop"
          type="button"
          onClick={onStop}
          aria-label="Stop"
          initial={still ? false : spun(-45)}
          animate={{ scale: 1, opacity: 1, rotate: 0 }}
          exit={still ? undefined : spun(45)}
          whileTap={still ? undefined : { scale: 0.9 }}
          transition={spring.snap}
          className="grid size-10 shrink-0 place-items-center rounded-full bg-fg text-canvas hover:opacity-90"
        >
          <Square className="size-3.5 fill-current" />
        </motion.button>
      ) : (
        <motion.button
          key="send"
          type="submit"
          disabled={!canSend}
          aria-label="Send"
          initial={still ? false : spun(45)}
          animate={{ scale: canSend ? 1 : 0.92, opacity: 1, rotate: 0 }}
          exit={still ? undefined : spun(-45)}
          whileTap={still || !canSend ? undefined : { scale: 0.9 }}
          transition={spring.snap}
          className="grid size-10 shrink-0 place-items-center rounded-full bg-fg text-canvas transition-colors hover:opacity-90 disabled:bg-sunk disabled:text-dim"
        >
          <ArrowUp className="size-5" />
        </motion.button>
      )}
    </AnimatePresence>
  );
};

export default Composer;
