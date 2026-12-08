import { Link, router, usePage } from '@inertiajs/react';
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
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="mb-1 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Coins</span>
                </h1>
                <AdminNav current="/admin/coins/" />
                <div className="mb-5">
                    <Link
                        href="/admin/coins/new/"
                        className="inline-block rounded-[10px] px-4 py-2 font-display text-sm font-bold"
                        style={{ background: 'var(--accent)', color: '#0a0e17' }}
                    >
                        + New Coin
                    </Link>
                </div>
                <p className="mb-6 text-sm" style={{ color: 'var(--muted)' }}>
                    Upload a custom photo per coin. It appears in the coin&apos;s icon slot on the store cards; coins
                    without a photo keep the default coin icon. Images only, up to 5 MB.
                </p>

                {flash?.error && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                        }}
                    >
                        {flash.error}
                    </div>
                )}
                {flash?.status && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(0,230,138,0.08)',
                            border: '1px solid rgba(0,230,138,0.3)',
                            color: 'var(--accent)',
                        }}
                    >
                        {flash.status}
                    </div>
                )}

                <div className="flex flex-col gap-4">
                    {coins.map((coin) => (
                        <div
                            key={coin.id}
                            className="flex items-center gap-4 rounded-2xl p-4"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                        >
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
                                className="rounded-[10px] px-4 py-2 font-display text-sm font-bold"
                                style={{
                                    background: 'var(--accent)',
                                    color: '#0a0e17',
                                    opacity: busy === coin.id ? 0.5 : 1,
                                }}
                            >
                                {coin.image_url ? 'Replace' : 'Upload'}
                            </button>
                            <Link
                                href={`/admin/coins/${coin.id}/edit/`}
                                className="rounded-[10px] px-4 py-2 text-sm font-semibold"
                                style={{
                                    background: 'rgba(255,255,255,0.05)',
                                    border: '1px solid var(--border)',
                                    color: 'var(--fg)',
                                }}
                            >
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
                                className="rounded-[10px] px-3 py-2 text-sm font-semibold"
                                style={{
                                    background: 'rgba(139,92,246,0.12)',
                                    border: '1px solid rgba(139,92,246,0.35)',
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
                                className="rounded-[10px] px-3 py-2 text-sm font-semibold"
                                style={{
                                    background: 'rgba(239,68,68,0.1)',
                                    border: '1px solid rgba(239,68,68,0.3)',
                                    color: '#f87171',
                                }}
                            >
                                <i className="fas fa-trash" />
                            </button>
                            {coin.image_url && (
                                <button
                                    type="button"
                                    onClick={() => router.post(`/admin/coins/${coin.id}/image/remove/`)}
                                    className="rounded-[10px] px-4 py-2 text-sm font-semibold"
                                    style={{
                                        background: 'rgba(239,68,68,0.1)',
                                        border: '1px solid rgba(239,68,68,0.3)',
                                        color: '#f87171',
                                    }}
                                >
                                    Remove
                                </button>
                            )}
                        </div>
                    ))}
                    {coins.length === 0 && (
                        <p className="text-sm" style={{ color: 'var(--muted)' }}>
                            No coins yet.
                        </p>
                    )}
                </div>
            </div>
        </Layout>
    );
}
