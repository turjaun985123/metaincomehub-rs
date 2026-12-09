import { Head, Link, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

function xsrfToken(): string {
    const match = document.cookie.match(/XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

interface AdminCoin {
    id: number;
    name: string;
    is_active: boolean;
    image_url: string | null;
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
        <Layout>
            <Head title="Admin · Coins" />
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="adm-title" style={{ marginBottom: '0.25rem' }}>
                    Admin · <span>Coins</span>
                </h1>
                <AdminNav current="/admin/coins/" />
                <div className="mb-5">
                    <Link href="/admin/coins/new/" className="adm-btn adm-btn-accent">
                        + New Coin
                    </Link>
                </div>
                <p className="adm-muted" style={{ marginBottom: '1.5rem' }}>
                    Upload a custom photo per coin. It appears in the coin&apos;s icon slot on the store cards; coins
                    without a photo keep the default coin icon. Images only, up to 5 MB.
                </p>

                {flash?.error && (
                    <div className="adm-error">{flash.error}</div>
                )}
                {flash?.status && (
                    <div className="adm-success">{flash.status}</div>
                )}

                <div className="flex flex-col gap-4">
                    {coins.map((coin) => (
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
                                    await fetch(`/admin/coins/${coin.id}/toggle-sender-token/`, {
                                        method: 'POST',
                                        credentials: 'same-origin',
                                        headers: { 'X-XSRF-TOKEN': xsrfToken(), 'X-Requested-With': 'XMLHttpRequest' },
                                    });
                                }}
                                className="adm-btn"
                                style={{
                                    background: 'rgba(139,92,246,0.12)',
                                    borderColor: 'rgba(139,92,246,0.35)',
                                    color: '#a78bfa',
                                }}
                            >
                                Token
                            </button>
                            <button
                                type="button"
                                onClick={() => {
                                    if (window.confirm(`Delete coin "${coin.name}" and its orders?`)) {
                                        router.post(`/admin/coins/${coin.id}/delete/`);
                                    }
                                }}
                                className="adm-btn adm-btn-danger"
                            >
                                <i className="fas fa-trash" />
                            </button>
                            {coin.image_url && (
                                <button
                                    type="button"
                                    onClick={() => router.post(`/admin/coins/${coin.id}/image/remove/`)}
                                    className="adm-btn adm-btn-danger"
                                >
                                    Remove
                                </button>
                            )}
                        </div>
                    ))}
                    {coins.length === 0 && <p className="adm-muted">No coins yet.</p>}
                </div>
            </div>
        </Layout>
    );
}
