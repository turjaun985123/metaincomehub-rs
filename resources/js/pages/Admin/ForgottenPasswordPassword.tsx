import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

/** Forgotten password, page 2 (user flow 2026-12-09): reached only
 * after the reset code has been confirmed on page 1 — the confirmed
 * state lives in the server session, so opening this URL directly
 * bounces back to page 1. This page takes ONLY the new password +
 * confirmation; submitting sets the password and burns the code. */
export default function AdminForgottenPasswordPassword() {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [password, setPassword] = useState('');
    const [confirmation, setConfirmation] = useState('');
    const [processing, setProcessing] = useState(false);

    const setNewPassword = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgottenpassword/password/',
            { password, password_confirmation: confirmation },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <div className="admin-login">
            <Head title="Admin · New password — MetaIncomeHub" />
            <div className="adm-card admin-login-card">
                <h1 className="adm-title">
                    Admin · <span>New password</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.25rem' }}>
                    Code confirmed. Choose a new password for the admin account.
                </p>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <form onSubmit={setNewPassword}>
                    <label className="adm-label" htmlFor="forgotten-password">
                        New password
                    </label>
                    <input
                        id="forgotten-password"
                        className="adm-input"
                        type="password"
                        autoComplete="new-password"
                        value={password}
                        onChange={(event) => setPassword(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="forgotten-confirmation">
                        Confirm new password
                    </label>
                    <input
                        id="forgotten-confirmation"
                        className="adm-input"
                        type="password"
                        autoComplete="new-password"
                        value={confirmation}
                        onChange={(event) => setConfirmation(event.target.value)}
                        style={{ marginBottom: '1.5rem' }}
                    />

                    <button
                        type="submit"
                        className="adm-btn adm-btn-accent"
                        disabled={processing}
                        style={{ width: '100%' }}
                    >
                        Set new password
                    </button>
                </form>
            </div>
        </div>
    );
}
