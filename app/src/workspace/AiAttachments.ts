import { useState } from "react";

import type { AiFile, AiOrderAttachments } from "../backend/BackendClient";

/** A file attached with 📎: what goes to the core and the picture to show before sending. */
export interface PickedFile extends AiFile {
  /** A data URL to show for a picture; `null` for any other file. */
  readonly preview: string | null;
}

/** The attachments of the order being written (#230): files and links. */
export interface AiAttachmentList {
  readonly files: readonly PickedFile[];
  readonly links: readonly string[];
  /** Whether anything is attached. */
  readonly any: boolean;
  /** Reads `picked` and attaches them, after those already attached. */
  addFiles(picked: readonly File[]): Promise<void>;
  /** Attaches the link `address`, if it is one and not attached yet; returns whether it was. */
  addLink(address: string): boolean;
  /** Takes the file at `index` off. */
  removeFile(index: number): void;
  /** Takes the link at `index` off. */
  removeLink(index: number): void;
  /** Takes everything off. */
  clear(): void;
  /** What goes along with the order. */
  toOrder(): AiOrderAttachments;
}

/** Reads `file` as a data URL. */
function readDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

/** The attachments of the order being written: they live only until it is sent. */
export function useAiAttachments(): AiAttachmentList {
  const [files, setFiles] = useState<readonly PickedFile[]>([]);
  const [links, setLinks] = useState<readonly string[]>([]);
  return {
    files,
    links,
    any: files.length > 0 || links.length > 0,
    async addFiles(picked) {
      const read: PickedFile[] = [];
      for (const file of picked) {
        const url = await readDataUrl(file);
        const mediaType = file.type;
        read.push({
          name: file.name,
          mediaType,
          data: url.slice(url.indexOf(",") + 1),
          preview: mediaType.startsWith("image/") ? url : null,
        });
      }
      setFiles((before) => [...before, ...read]);
    },
    addLink(address) {
      const link = address.trim();
      if (!/^https?:\/\/\S+$/i.test(link) || links.includes(link)) {
        return false;
      }
      setLinks((before) => [...before, link]);
      return true;
    },
    removeFile: (index) => setFiles((before) => before.filter((_, other) => other !== index)),
    removeLink: (index) => setLinks((before) => before.filter((_, other) => other !== index)),
    clear() {
      setFiles([]);
      setLinks([]);
    },
    toOrder: () => ({
      files: files.map(({ name, mediaType, data }) => ({ name, mediaType, data })),
      links: [...links],
    }),
  };
}
