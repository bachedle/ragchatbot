import { useEffect, useRef, useState } from 'react'
import type { DocumentFile } from './types'

function downloadAll(files: DocumentFile[]) {
  for (const file of files) {
    const anchor = document.createElement('a')
    anchor.href = file.url
    anchor.download = file.name
    document.body.append(anchor)
    anchor.click()
    anchor.remove()
  }
}

export function DocumentPreviews({ files }: { files: DocumentFile[] }) {
  const [active, setActive] = useState(0)
  const section = useRef<HTMLElement>(null)

  useEffect(() => {
    if (files.length > 0) {
      section.current?.scrollIntoView({ behavior: 'smooth', block: 'start' })
    }
  }, [files])

  if (files.length === 0) {
    return null
  }
  const index = Math.min(active, files.length - 1)
  const file = files[index]
  return (
    <section ref={section} className="previews" aria-label="Generated documents">
      <div className="previews-head">
        <h2 className="panel-title">Documents</h2>
        <button type="button" className="ghost" onClick={() => downloadAll(files)}>
          Download All
        </button>
      </div>
      <div className="preview-tabs" role="tablist" aria-label="Document files">
        {files.map((entry, position) => (
          <button
            key={entry.name}
            type="button"
            role="tab"
            aria-selected={position === index}
            className={position === index ? 'is-active' : ''}
            onClick={() => setActive(position)}
          >
            {entry.name}
          </button>
        ))}
      </div>
      <div className="preview-pane" role="tabpanel" aria-label="Document preview">
        {file.pdf_url ? (
          <iframe title={file.name} src={file.pdf_url} />
        ) : (
          <p className="empty">No PDF for this run. The original is ready to download.</p>
        )}
        <div className="preview-actions">
          <a className="link-button" href={file.url}>
            Download original
          </a>
          {file.pdf_url && (
            <a className="link-button" href={file.pdf_url} target="_blank" rel="noreferrer">
              Open PDF
            </a>
          )}
        </div>
      </div>
    </section>
  )
}
