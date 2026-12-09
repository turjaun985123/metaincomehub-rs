interface Props {
    open: boolean;
    message: string;
    confirmLabel: string;
    onConfirm: () => void;
    onCancel: () => void;
}

/** In-app confirmation dialog for destructive admin actions, styled
 * with the .adm-modal-* helpers in app.css (replaces window.confirm,
 * which did not say clearly what was about to happen). Nothing runs
 * until the admin presses the confirm button; Cancel (or a click on
 * the backdrop) closes the dialog with no request sent. */
export default function ConfirmModal({ open, message, confirmLabel, onConfirm, onCancel }: Props) {
    if (!open) return null;
    return (
        <div
            className="adm-modal-overlay"
            onClick={onCancel}
            role="presentation"
        >
            <div
                className="adm-modal"
                role="alertdialog"
                aria-modal="true"
                aria-label={confirmLabel}
                onClick={(e) => e.stopPropagation()}
            >
                <p className="adm-modal-message">{message}</p>
                <div className="adm-modal-actions">
                    <button type="button" className="adm-btn" onClick={onCancel}>
                        Cancel
                    </button>
                    <button type="button" className="adm-btn adm-btn-danger" onClick={onConfirm}>
                        {confirmLabel}
                    </button>
                </div>
            </div>
        </div>
    );
}
