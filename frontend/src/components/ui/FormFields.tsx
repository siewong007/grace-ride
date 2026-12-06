import { InputHTMLAttributes, ReactNode, useId, useState } from 'react';
import { Eye, EyeOff, Paperclip } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { uploadFile } from '../../api';

export interface FieldProps {
  label: string;
  hint?: ReactNode;
  error?: ReactNode;
  as?: 'label' | 'div' | 'fieldset';
  children: ReactNode;
}

export function Field({
  label,
  hint,
  error,
  as = 'label',
  children,
}: FieldProps) {
  const labelId = useId();
  const className = `field ${error ? 'has-error' : ''}`.trim();
  const feedback = (
    <>
      {hint && !error && <small className="hint">{hint}</small>}
      {error && <span className="field-error" role="alert">{error}</span>}
    </>
  );

  if (as === 'fieldset') {
    return (
      <fieldset className={className}>
        <legend>{label}</legend>
        {children}
        {feedback}
      </fieldset>
    );
  }

  if (as === 'div') {
    return (
      <div className={className} role="group" aria-labelledby={labelId}>
        <span id={labelId}>{label}</span>
        {children}
        {feedback}
      </div>
    );
  }

  return (
    <label className={className}>
      <span>{label}</span>
      {children}
      {feedback}
    </label>
  );
}

export function FileInput({
  label,
  value,
  onChange,
  onFileSelected,
  accept = 'image/*,application/pdf',
}: {
  label: string;
  value: number | null;
  onChange: (id: number | null) => void;
  onFileSelected?: (file: File) => void;
  accept?: string;
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [name, setName] = useState<string>('');
  return (
    <div className="field">
      <span>{label}</span>
      <label className="check upload">
        <input
          type="file"
          accept={accept}
          className="sr-only"
          onChange={async (e) => {
            const picked = e.target.files?.[0];
            if (!picked) return;
            setBusy(true);
            setErr(null);
            try {
              let toUpload = picked;
              if (picked.type.startsWith('image/')) {
                try {
                  const { stripImageMetadataLocal } = await import('../../wasm/member');
                  const buf = new Uint8Array(await picked.arrayBuffer());
                  const clean = await stripImageMetadataLocal(buf);
                  if (clean.byteLength !== buf.byteLength) {
                    toUpload = new File(
                      [new Uint8Array(clean)],
                      picked.name,
                      { type: picked.type, lastModified: picked.lastModified },
                    );
                  }
                } catch {
                  // Best-effort client EXIF scrub; server still validates and strips strictly.
                }
              }
              onFileSelected?.(toUpload);
              const r = await uploadFile(toUpload);
              setName(toUpload.name);
              onChange(r.id);
            } catch (x) {
              setErr((x as Error).message);
            } finally {
              setBusy(false);
            }
          }}
        />
        <Paperclip size={16} aria-hidden="true" />
        {busy ? t('uploading') : value ? t('uploaded', { name: name || '' }).trim() : t('chooseFile')}
      </label>
      {err && <small className="error">{err}</small>}
    </div>
  );
}

export type PasswordInputProps = Omit<InputHTMLAttributes<HTMLInputElement>, 'type'>;

export function PasswordInput({ className = 'input', ...props }: PasswordInputProps) {
  const { t } = useTranslation('common');
  const [visible, setVisible] = useState(false);
  return (
    <div className="password-input-wrap">
      <input
        className={className}
        type={visible ? 'text' : 'password'}
        {...props}
      />
      <button
        type="button"
        className="password-toggle-btn"
        aria-label={visible ? t('hidePassword') : t('showPassword')}
        aria-pressed={visible}
        onClick={() => setVisible((v) => !v)}
      >
        {visible ? <EyeOff size={18} aria-hidden="true" /> : <Eye size={18} aria-hidden="true" />}
      </button>
    </div>
  );
}

export function ReceiptLink({ id, label }: { id?: number | null; label?: string }) {
  const { t } = useTranslation();
  if (!id) return null;
  return (
    <a className="btn sm" href={`/api/files/${id}`} target="_blank" rel="noreferrer">
      {label ?? t('viewReceipt')}
    </a>
  );
}
