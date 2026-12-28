import { useState } from "react";
import { addFiles } from "./files";

/** The message being written: its text, its files, and why the last file was refused. */
export const useDraft = () => {
  const [text, setText] = useState("");
  const [files, setFiles] = useState<File[]>([]);
  const [fileError, setFileError] = useState<string | null>(null);

  const attach = (more: File[]) => {
    const next = addFiles(files, more);
    setFiles(next.files);
    setFileError(next.error);
  };

  const removeFile = (index: number) => {
    setFiles((all) => all.filter((_, at) => at !== index));
    setFileError(null);
  };

  const clear = () => {
    setText("");
    setFiles([]);
    setFileError(null);
  };

  return { text, setText, files, fileError, attach, removeFile, clear };
};
