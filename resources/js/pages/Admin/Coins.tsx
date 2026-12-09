import { Head, Link, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import AdminLayout from '../../components/AdminLayout';
import ConfirmModal from '../../components/ConfirmModal';

function xsrfToken(): string {
    const match = document.cookie.match(/XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

interface AdminCoin {
    id: number;
    name: string;
    is_active: boolean;
    image_url: string | null;
    require_sender_token: boolean;
}

interface Props {
    coins: AdminCoin[];
}

/** Custom admin panel — coin photo management (live-only feature: each
 * coin shows a distinct uploaded photo on its store card). */
export default function AdminCoins({ coins }: Props) {
    const page = usePage();
    const flash = page.flash as { error?: string; status?: string } | undefined;
    const inputs = useRef<Record<number, HTMLInputElement | null>>({});
    const [busy, setBusy] = useState<number | null>(null);
    // Sender-token toggle state per coin, seeded from props and updated
    // from the toggle endpoint's response so the ON/OFF state the admin
    // sees is always the saved state (2026-12-09 clarity fix).
    const [tokenOn, setTokenOn] = useState<Record<number, boolean>>({});
    // Destructive actions (delete coin / remove photo) ask first via
    // ConfirmModal; nothing is posted until the admin confirms.
    const [pending, setPending] = useState<{ kind: 'delete' | 'photo'; coin: AdminCoin } | null>(null);

    const upload = (coinId: number, file: File | null) => {
        if (!file) return;
        const data = new FormData();
        data.append('image', file);
        setBusy(coinId);
        router.post(`/admin/coins/${coinId}/image/`, data, {
            forceFormData: true,
            onFinish: () => setBusy(null),
        });
    };

    return (
        <AdminLayout current="/admin/coins/">
            <Head title="Admin · Coins" />
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="adm-title" style={{ marginBottom: '0.25rem' }}>
                    Admin · <span>Coins</span>
                </h1>
                <div className="mb-5">
                    <Link href="/admin/coins/new/" className="adm-btn adm-btn-accent">
                        + New Coin
                    </Link>
                </div>
                <p className="adm-muted" style={{ marginBottom: '1.5rem' }}>
                    Upload a custom photo per coin. It appears in the coin&apos;s icon slot on the store cards; coins
                    without a photo keep the default coin icon. Images only, up to 5 MB.
                </p>

                {flash?.error && <div className="adm-error">{flash.error}</div>}
                {flash?.status && <div className="adm-success">{flash.status}</div>}

                <div className="flex flex-col gap-4">
                    {coins.map((coin) => {
                        const senderTokenRequired = tokenOn[coin.id] ?? coin.require_sender_token;
                        return (
                            <div key={coin.id} className="adm-card flex items-center gap-4">
                                {coin.image_url ? (
                                    <img
                                        src={coin.image_url}
                                        alt={coin.name}
                                        className="h-14 w-14 shrink-0 rounded-xl object-cover"
                                        style={{ border: '1px solid var(--accent)' }}
                                    />
                                ) : (
                                    <div
                                        className="flex h-14 w-14 shrink-0 items-center justify-center rounded-xl text-2xl"
                                        style={{
                                            background: 'var(--accent-dim)',
                                            border: '1px solid var(--accent)',
                                            color: 'var(--accent)',
                                        }}
                                    >
                                        <i className="fas fa-coins" />
                                    </div>
                                )}
                                <div className="min-w-0 flex-1">
                                    <div className="font-display font-bold">{coin.name}</div>
                                    <div className="text-xs" style={{ color: 'var(--muted)' }}>
                                        {coin.is_active ? 'Active' : 'Inactive'} ·{' '}
                                        {coin.image_url ? 'Custom photo set' : 'Default icon'}
                                        {senderTokenRequired && ' · Sender token required'}
                                    </div>
                                </div>
                                <input
                                    ref={(el) => {
                                        inputs.current[coin.id] = el;
                                    }}
                                    type="file"
                                    accept="image/*"
                                    className="hidden"
                                    onChange={(e) => upload(coin.id, e.target.files?.[0] ?? null)}
                                />
                                <button
                                    type="button"
                                    disabled={busy === coin.id}
                                    onClick={() => inputs.current[coin.id]?.click()}
                                    className="adm-btn adm-btn-accent"
                                >
                                    {coin.image_url ? 'Replace' : 'Upload'}
                                </button>
                                <Link href={`/admin/coins/${coin.id}/edit/`} className="adm-btn">
                                    Edit
                                </Link>
                                <button
                                    type="button"
                                    title="Toggle sender token requirement"
                                    onClick={async () => {
                                        const response = await fetch(`/admin/coins/${coin.id}/toggle-sender-token/`, {
                                            method: 'POST',
                                            credentials: 'same-origin',
                                            headers: {
                                                'X-XSRF-TOKEN': xsrfToken(),
                                                'X-Requested-With': 'XMLHttpRequest',
                                            },
                                        });
                                        const result = (await response.json()) as { ok?: boolean; value?: boolean };
                                        if (result.ok && typeof result.value === 'boolean') {
                                            setTokenOn((prev) => ({ ...prev, [coin.id]: result.value as boolean }));
                                        }
                                    }}
                                    className="adm-btn"
                                    style={
                                        senderTokenRequired
                                            ? {
                                                  background: 'var(--accent)',
                                                  borderColor: 'var(--accent)',
                                                  color: '#0a0e17',
                                              }
                                            : { color: 'var(--muted)' }
                                    }
                                >
                                    Token: {senderTokenRequired ? 'ON' : 'OFF'}
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setPending({ kind: 'delete', coin })}
                                    className="adm-btn adm-btn-danger"
                                >
                                    <i className="fas fa-trash" /> Delete coin
                                </button>
                                {coin.image_url && (
                                    <button
                                        type="button"
                                        onClick={() => setPending({ kind: 'photo', coin })}
                                        className="adm-btn adm-btn-danger"
                                    >
                                        <i className="fas fa-image" /> Remove photo
                                    </button>
                                )}
                            </div>
                        );
                    })}
                    {coins.length === 0 && <p className="adm-muted">No coins yet.</p>}
                </div>
            </div>
            <ConfirmModal
                open={pending !== null}
                message={
                    pending?.kind === 'delete'
                        ? `Delete coin "${pending.coin.name}" and its orders? This cannot be undone.`
                        : `Remove the photo for coin "${pending?.coin.name}"?`
                }
                confirmLabel={pending?.kind === 'delete' ? 'Delete coin' : 'Remove photo'}
                onCancel={() => setPending(null)}
                onConfirm={() => {
                    if (!pending) return;
                    if (pending.kind === 'delete') {
                        router.post(`/admin/coins/${pending.coin.id}/delete/`);
                    } else {
                        router.post(`/admin/coins/${pending.coin.id}/image/remove/`);
                    }
                    setPending(null);
                }}
            />
        </AdminLayout>
    );
}
