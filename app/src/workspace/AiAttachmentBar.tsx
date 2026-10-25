import { useRef, useState } from "react";

import type { AiAttachmentList } from "./AiAttachments";
import "./AiAttachmentBar.css";

/** What 📎 offers in the file dialog: pictures, PDFs and text. */
const ACCEPTED = "image/png,image/jpeg,image/gif,image/webp,application/pdf,text/*,.md,.csv,.json";

/**
 * Attachments of the order being written (#230): 📎 for pictures, PDFs and text files, and a
 * field for links. What is attached stands in the list „Anhänge“ under it — a thumbnail for a
 * picture, the name for any other file, the address for a link — each with a button to take
 * it off. They are only context for the AI: nothing is copied into the project.
 */
export function AiAttachmentBar({ list }: { list: AiAttachmentList }) {
  const picker = useRef<HTMLInputElement>(null);
  const [address, setAddress] = useState("");
  const [refused, setRefused] = useState(false);

  function addLink() {
    const link = address.trim();
    if (link === "") {
      return;
    }
    if (list.addLink(link) || list.links.includes(link)) {
      setAddress("");
    } else {
      setRefused(true);
    }
  }

  return (
    <>
      <div className="ai-chat-attach">
        <button
          type="button"
          className="btn"
          aria-label="Datei anhängen"
          title="Bild, PDF oder Textdatei anhängen"
          onClick={() => picker.current?.click()}
        >
          📎
        </button>
        <input
          ref={picker}
          type="file"
          hidden
          multiple
          accept={ACCEPTED}
          aria-label="Datei auswählen"
          onChange={(event) => {
            const picked = [...(event.target.files ?? [])];
            event.target.value = "";
            void list.addFiles(picked);
          }}
        />
        <input
          type="text"
          className="field-input ai-chat-attach-link"
          aria-label="Link anhängen"
          placeholder="Link anhängen (https://…)"
          value={address}
          onChange={(event) => {
            setAddress(event.target.value);
            setRefused(false);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing) {
              event.preventDefault();
              addLink();
            }
          }}
        />
        <button
          type="button"
          className="btn"
          aria-label="Link hinzufügen"
          disabled={address.trim() === ""}
          onClick={addLink}
        >
          +
        </button>
      </div>
      {refused ? (
        <p className="ai-chat-hint" role="alert">
          Das ist keine Adresse: ein Link beginnt mit http:// oder https://.
        </p>
      ) : null}
      {list.any ? (
        <ul className="ai-chat-attachments" aria-label="Anhänge">
          {list.files.map((file, index) => (
            <li key={`file-${index}-${file.name}`} className="ai-chat-attachment">
              {file.preview === null ? (
                <span aria-hidden="true">{file.mediaType === "application/pdf" ? "📄" : "📝"}</span>
              ) : (
                <img className="ai-chat-thumbnail" src={file.preview} alt={file.name} />
              )}
              <span className="ai-chat-attachment-name">{file.name}</span>
              <button
                type="button"
                className="btn"
                aria-label={`Anhang entfernen: ${file.name}`}
                onClick={() => list.removeFile(index)}
              >
                ×
              </button>
            </li>
          ))}
          {list.links.map((link, index) => (
            <li key={`link-${link}`} className="ai-chat-attachment">
              <span aria-hidden="true">🔗</span>
              <span className="ai-chat-attachment-name">{link}</span>
              <button
                type="button"
                className="btn"
                aria-label={`Anhang entfernen: ${link}`}
                onClick={() => list.removeLink(index)}
              >
                ×
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </>
  );
}
