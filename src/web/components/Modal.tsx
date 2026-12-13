import { useEffect, useRef, type ReactNode } from 'react';

/** A modal dialog: Escape or a click beside it closes it. */
export const Modal = ({ label, onClose, children }: { label: string; onClose: () => void; children: ReactNode }) => {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = ref.current;
    if (dialog && !dialog.open) dialog.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog ref={ref} className="modal" aria-label={label}
      onCancel={(e) => { e.preventDefault(); onClose(); }}
      onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="modal__content">{children}</div>
    </dialog>
  );
};
