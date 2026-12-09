import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

/** Forgotten password — the user's design (2026-12-09). This page is
 * deliberately NOT linked from the login page: admins save this URL
 * ahead of time (Dashboard → Security card) together with the
 * recovery Telegram ID stored on their account. The page identifies
 * the account by that Telegram ID ONLY (user ruling 2026-12-09: no
 * username/user-id entry — otherwise anyone could spray meaningless
 * requests). This page both sends the 6-digit code (via the bot, to
 * the saved ID) and confirms it; only a confirmed code leads to the
 * password page, where the new password is set. Responses are always
 * generic — no account enumeration. */
export default function AdminForgottenPassword() {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [telegramId, setTelegramId] = useState('');
    const [code, setCode] = useState('');
    const [processing, setProcessing] = useState(false);

    const requestCode = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgottenpassword',
            { telegram_id: telegramId },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    const confirmCode = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgottenpassword/confirm/',
            { code },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <div className="admin-login">
            <Head title="Admin · Forgotten password — MetaIncomeHub" />
            <div className="adm-card admin-login-card">
                <h1 className="adm-title">
                    Admin · <span>Forgotten password</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.25rem' }}>
                    Enter the Telegram ID you saved in Dashboard → Security. If it matches an admin account, the bot
                    will send a 6-digit reset code to it (valid for 10 minutes). Confirm the code below to continue to
                    the new-password page.
                </p>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <form onSubmit={requestCode}>
                    <label className="adm-label" htmlFor="forgotten-telegram-id">
                        Telegram ID
                    </label>
                    <input
                        id="forgotten-telegram-id"
                        className="adm-input"
                        type="text"
                        inputMode="numeric"
                        autoComplete="off"
                        value={telegramId}
                        onChange={(event) => setTelegramId(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />
                    <button
                        type="submit"
                        className="adm-btn adm-btn-accent"
                        disabled={processing}
                        style={{ width: '100%' }}
                    >
                        Send reset code
                    </button>
                </form>

                <hr style={{ border: 'none', borderTop: '1px solid rgba(255,255,255,0.08)', margin: '1.5rem 0' }} />

                <form onSubmit={confirmCode}>
                    <label className="adm-label" htmlFor="forgotten-code">
                        Reset code
                    </label>
                    <input
                        id="forgotten-code"
                        className="adm-input"
                        type="text"
                        inputMode="numeric"
                        autoComplete="one-time-code"
                        value={code}
                        onChange={(event) => setCode(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />
                    <button
                        type="submit"
                        className="adm-btn adm-btn-accent"
                        disabled={processing}
                        style={{ width: '100%' }}
                    >
                        Confirm code
                    </button>
                </form>
            </div>
        </div>
    );
}
