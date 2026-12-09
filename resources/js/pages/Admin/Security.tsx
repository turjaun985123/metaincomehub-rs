import { Head, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

interface Props {
    recovery_telegram_id: string;
}

/**
 * Security section (user order 2026-12-09): password recovery lives
 * here, in its own nav section after Configs — it used to be a card
 * on the Dashboard. The form posts to the same endpoint as before;
 * the recovery link itself stays unlinked from the login page by
 * design, so the admin copies it from here ahead of time.
 */
export default function AdminSecurity({ recovery_telegram_id }: Props) {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [telegramId, setTelegramId] = useState(recovery_telegram_id);
    const [copied, setCopied] = useState(false);
    const linkRef = useRef<HTMLInputElement>(null);
    const recoveryUrl = `${typeof window !== 'undefined' ? window.location.origin : ''}/admin/forgottenpassword`;

    const saveRecoveryId = () => {
        router.post('/admin/security/recovery-telegram/', { telegram_id: telegramId });
    };

    const copyLink = async () => {
        try {
            await navigator.clipboard.writeText(recoveryUrl);
        } catch {
            linkRef.current?.select();
            document.execCommand('copy');
        }
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    return (
        <AdminLayout current="/admin/security/">
            <Head title="Admin · Security" />
            <div className="mx-auto max-w-[1100px] px-4 py-8 sm:px-6">
                <h1 className="adm-title">
                    Admin · <span>Security</span>
                </h1>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <h2 className="mb-3 font-display text-base font-bold">Password recovery</h2>
                <div className="adm-card">
                    <p className="adm-muted" style={{ marginBottom: '1rem' }}>
                        {
                            'Before you ever forget your password, save your Telegram ID here and copy the recovery link somewhere safe. If you get locked out, open the recovery link — the bot will send a one-time reset code to this Telegram ID.'
                        }
                    </p>
                    <label className="adm-label" htmlFor="recovery-telegram-id">
                        Recovery Telegram ID
                    </label>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            id="recovery-telegram-id"
                            className="adm-input"
                            type="text"
                            inputMode="numeric"
                            placeholder="e.g. 123456789"
                            value={telegramId}
                            onChange={(event) => setTelegramId(event.target.value)}
                            style={{ maxWidth: '16rem' }}
                        />
                        <button type="button" className="adm-btn adm-btn-accent" onClick={saveRecoveryId}>
                            Save
                        </button>
                    </div>
                    <label className="adm-label" htmlFor="recovery-link" style={{ marginTop: '1rem' }}>
                        Recovery link (keep a copy)
                    </label>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            id="recovery-link"
                            ref={linkRef}
                            className="adm-input"
                            type="text"
                            readOnly
                            value={recoveryUrl}
                            onFocus={(event) => event.target.select()}
                            style={{ maxWidth: '26rem' }}
                        />
                        <button type="button" className="adm-btn" onClick={copyLink}>
                            {copied ? 'Copied ✓' : 'Copy link'}
                        </button>
                    </div>
                </div>
            </div>
        </AdminLayout>
    );
}
