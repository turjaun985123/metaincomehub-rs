import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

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
    is_hidden: boolean;
}

interface Props {
    coins: AdminCoin[];
    hidden_coins: AdminCoin[];
}

/** Custom admin panel — coin photo management (live-only feature: each
 * coin shows a distinct uploaded photo on its store cards). */
export default function AdminCoins({ coins, hidden_coins }: Props) {
    const page = usePage();
    const flash = page.flash as { error?: string; status?: string } | undefined;
    const inputs = useRef<Record<number, HTMLInputElement | null>>({});
    const [busy, setBusy] = useState<number | null>(null);
    // Sender-token toggle state per coin, seeded from props and updated
    // from the toggle endpoint's response so the ON/OFF state the admin
    // sees is always the saved state (2026-12-09 clarity fix).
    const [tokenOn, setTokenOn] = useState<Record<number, boolean>>({});
    // Hidden state per coin, same pattern as the token toggle: seeded
    // from props, updated from the toggle-hidden response; the coin
    // moves between the main list and the Hidden coins section at once.
    const [hiddenOn, setHiddenOn] = useState<Record<number, boolean>>({});
    // Destructive actions (delete coin / remove photo) ask first via
    // ConfirmModal; nothing is posted until the admin confirms.
    const [pending, setPending] = useState<{ kind: 'delete' | 'photo'; coin: AdminCoin } | null>(null);
    // List-page reorder (user order 2026-12-09): the visible rows render
    // in `orderIds` sequence — drag by the grip handle or step with the
    // ↑/↓ buttons; every change is posted to the reorder endpoint at
    // once, and a failed save reloads so the page never shows an order
    // the database does not have.
    const [orderIds, setOrderIds] = useState<number[]>(() => coins.map((coin) => coin.id));
    const [armedId, setArmedId] = useState<number | null>(null);
    const [dragId, setDragId] = useState<number | null>(null);
    const [dropTargetId, setDropTargetId] = useState<number | null>(null);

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

    const toggle = async (coinId: number, path: string, apply: (value: boolean) => void) => {
        const response = await fetch(`/admin/coins/${coinId}/${path}/`, {
            method: 'POST',
            credentials: 'same-origin',
            headers: {
                'X-XSRF-TOKEN': xsrfToken(),
                'X-Requested-With': 'XMLHttpRequest',
            },
        });
        const result = (await response.json()) as { ok?: boolean; value?: boolean };
        if (result.ok && typeof result.value === 'boolean') {
            apply(result.value);
        }
    };

    const isHidden = (coin: AdminCoin) => hiddenOn[coin.id] ?? coin.is_hidden;
    const allCoins = [...coins, ...hidden_coins];
    const visibleCoins = allCoins.filter((coin) => !isHidden(coin));
    const hiddenCoins = allCoins.filter((coin) => isHidden(coin));

    // Keep `orderIds` in step with the visible set: coins that stay
    // visible keep their sequence, newly visible coins join at the end.
    const visibleKey = visibleCoins.map((coin) => coin.id).join(',');
    useEffect(() => {
        setOrderIds((prev) => {
            const current = visibleKey ? visibleKey.split(',').map(Number) : [];
            const kept = prev.filter((id) => current.includes(id));
            const added = current.filter((id) => !kept.includes(id));
            return [...kept, ...added];
        });
    }, [visibleKey]);

    const orderedVisible = orderIds
        .map((id) => visibleCoins.find((coin) => coin.id === id))
        .filter((coin): coin is AdminCoin => coin !== undefined);

    const saveOrder = async (ids: number[]) => {
        try {
            const response = await fetch('/admin/coins/reorder/', {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    'Content-Type': 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                    'X-Requested-With': 'XMLHttpRequest',
                },
                body: JSON.stringify({ coin_ids: ids }),
            });
            const result = (await response.json()) as { ok?: boolean };
            if (!result.ok) {
                router.reload();
            }
        } catch {
            router.reload();
        }
    };

    const applyOrder = (ids: number[]) => {
        setOrderIds(ids);
        void saveOrder(ids);
    };

    const moveCoin = (coinId: number, delta: number) => {
        const ids = orderedVisible.map((coin) => coin.id);
        const index = ids.indexOf(coinId);
        const target = index + delta;
        if (index < 0 || target < 0 || target >= ids.length) return;
        [ids[index], ids[target]] = [ids[target], ids[index]];
        applyOrder(ids);
    };

    const dropOnCoin = (targetId: number) => {
        if (dragId === null || dragId === targetId) return;
        const ids = orderedVisible.map((coin) => coin.id);
        const from = ids.indexOf(dragId);
        const to = ids.indexOf(targetId);
        if (from < 0 || to < 0) return;
        ids.splice(from, 1);
        ids.splice(to, 0, dragId);
        applyOrder(ids);
    };

    const renderCoinRow = (coin: AdminCoin, reorder?: { index: number; total: number }) => {
        const senderTokenRequired = tokenOn[coin.id] ?? coin.require_sender_token;
        const hidden = isHidden(coin);
        return (
            <div
                key={coin.id}
                className={`adm-card adm-coin-row${reorder && dropTargetId === coin.id ? ' adm-coin-row-drop' : ''}`}
                draggable={reorder ? armedId === coin.id : undefined}
                onDragStart={
                    reorder
                        ? (event) => {
                              setDragId(coin.id);
                              event.dataTransfer.effectAllowed = 'move';
                          }
                        : undefined
                }
                onDragEnd={
                    reorder
                        ? () => {
                              setDragId(null);
                              setArmedId(null);
                              setDropTargetId(null);
                          }
                        : undefined
                }
                onDragOver={
                    reorder
                        ? (event) => {
                              if (dragId !== null && dragId !== coin.id) {
                                  event.preventDefault();
                                  event.dataTransfer.dropEffect = 'move';
                                  setDropTargetId(coin.id);
                              }
                          }
                        : undefined
                }
                onDrop={
                    reorder
                        ? (event) => {
                              event.preventDefault();
                              dropOnCoin(coin.id);
                              setDragId(null);
                              setArmedId(null);
                              setDropTargetId(null);
                          }
                        : undefined
                }
            >
                {reorder && (
                    <div className="adm-coin-rail">
                        <button
                            type="button"
                            className="adm-coin-rail-btn"
                            aria-label={`Move ${coin.name} up`}
                            title="Move up"
                            disabled={reorder.index === 0}
                            onClick={() => moveCoin(coin.id, -1)}
                        >
                            <i className="fas fa-chevron-up" />
                        </button>
                        <span
                            className="adm-coin-grip"
                            title="Drag to reorder"
                            onPointerDown={() => setArmedId(coin.id)}
                            onPointerUp={() => setArmedId(null)}
                        >
                            <i className="fas fa-grip-vertical" />
                        </span>
                        <button
                            type="button"
                            className="adm-coin-rail-btn"
                            aria-label={`Move ${coin.name} down`}
                            title="Move down"
                            disabled={reorder.index === reorder.total - 1}
                            onClick={() => moveCoin(coin.id, 1)}
                        >
                            <i className="fas fa-chevron-down" />
                        </button>
                    </div>
                )}
                <div className="adm-coin-info">
                    {coin.image_url ? (
                        <img src={coin.image_url} alt={coin.name} className="adm-coin-thumb" />
                    ) : (
                        <div className="adm-coin-thumb adm-coin-thumb-icon">
                            <i className="fas fa-coins" />
                        </div>
                    )}
                    <div className="adm-coin-text">
                        <div className="adm-coin-name font-display font-bold">{coin.name}</div>
                        <div className="text-xs" style={{ color: 'var(--muted)' }}>
                            {coin.is_active ? 'Active' : 'Inactive'} ·{' '}
                            {coin.image_url ? 'Custom photo set' : 'Default icon'}
                            {senderTokenRequired && ' · Sender token required'}
                            {hidden && ' · Hidden'}
                        </div>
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
                <div className="adm-coin-actions">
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
                        onClick={() =>
                            toggle(coin.id, 'toggle-sender-token', (value) =>
                                setTokenOn((prev) => ({ ...prev, [coin.id]: value })),
                            )
                        }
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
                        title="Toggle coin visibility on the public site"
                        onClick={() =>
                            toggle(coin.id, 'toggle-hidden', (value) =>
                                setHiddenOn((prev) => ({ ...prev, [coin.id]: value })),
                            )
                        }
                        className="adm-btn"
                        style={
                            hidden
                                ? {
                                      background: 'var(--accent)',
                                      borderColor: 'var(--accent)',
                                      color: '#0a0e17',
                                  }
                                : { color: 'var(--muted)' }
                        }
                    >
                        Hide: {hidden ? 'ON' : 'OFF'}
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
            </div>
        );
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
                    without a photo keep the default coin icon. Images only, up to 5 MB. Drag a coin by its grip — or
                    use the ↑ / ↓ buttons — to change the order buyers see.
                </p>

                {flash?.error && <div className="adm-error">{flash.error}</div>}
                {flash?.status && <div className="adm-success">{flash.status}</div>}

                <div className="flex flex-col gap-4">
                    {orderedVisible.map((coin, index) =>
                        renderCoinRow(coin, { index, total: orderedVisible.length }),
                    )}
                    {allCoins.length === 0 && <p className="adm-muted">No coins yet.</p>}
                </div>

                {hiddenCoins.length > 0 && (
                    <>
                        <h2 className="adm-title" style={{ marginTop: '2.5rem', marginBottom: '1rem' }}>
                            Hidden <span>coins</span>{' '}
                            <span className="text-base" style={{ color: 'var(--muted)' }}>
                                ({hiddenCoins.length})
                            </span>
                        </h2>
                        <p className="adm-muted" style={{ marginBottom: '1.5rem' }}>
                            Hidden coins do not appear on the public site and cannot be ordered. Turn Hide off to bring
                            a coin back.
                        </p>
                        <div className="flex flex-col gap-4">{hiddenCoins.map((coin) => renderCoinRow(coin))}</div>
                    </>
                )}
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
