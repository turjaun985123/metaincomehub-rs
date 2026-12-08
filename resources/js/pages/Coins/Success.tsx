import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface Props {
    order: {
        order_id: string;
        coin_name: string;
        coin_amount: number;
        total_amount: string;
        status: string;
        created_at: string;
    };
}

/** Source `coins/order_success.html`. */
export default function OrderSuccess({ order }: Props) {
    return (
        <Layout>
            <div className="flex min-h-[60vh] items-center justify-center py-10">
                <div
                    className="w-full max-w-[460px] rounded-3xl p-11 text-center"
                    style={{
                        background: 'rgba(15,21,32,0.7)',
                        backdropFilter: 'blur(20px)',
                        border: '1px solid rgba(0,230,138,0.15)',
                        boxShadow: '0 24px 60px rgba(0,0,0,0.4)',
                    }}
                >
                    <div className="mb-5 text-6xl" style={{ color: 'var(--accent)' }}>
                        <i className="fas fa-check-circle" />
                    </div>
                    <h1 className="mb-3 font-display text-3xl font-extrabold">
                        Order <span style={{ color: 'var(--accent)' }}>Submitted!</span>
                    </h1>
                    <p className="mb-7 leading-relaxed" style={{ color: 'var(--muted)' }}>
                        Your order has been received and sent to our team.
                        <br />
                        We&apos;ll process it as soon as possible.
                    </p>
                    <div
                        className="mb-8 rounded-xl px-6 py-4"
                        style={{
                            background: 'rgba(0,230,138,0.06)',
                            border: '1px solid rgba(0,230,138,0.15)',
                        }}
                    >
                        <div
                            className="mb-1 text-xs font-semibold tracking-wide uppercase"
                            style={{ color: 'var(--muted)' }}
                        >
                            Order ID
                        </div>
                        <div className="font-display text-3xl font-extrabold" style={{ color: 'var(--accent)' }}>
                            #{order.order_id}
                        </div>
                    </div>
                    <Link
                        href="/coins/"
                        className="inline-flex items-center gap-2 rounded-[10px] px-7 py-3.5 font-display font-extrabold"
                        style={{
                            background: 'var(--accent)',
                            color: '#0a0e17',
                            boxShadow: '0 4px 20px rgba(0,230,138,0.3)',
                        }}
                    >
                        ← Back to Store
                    </Link>
                </div>
            </div>
        </Layout>
    );
}
