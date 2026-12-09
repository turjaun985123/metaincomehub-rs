import { Head, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface Props {
    order: {
        order_id: string;
        coin_name: string;
        coin_amount: string;
        total_amount: string;
        status: string;
        created_at: string;
    };
}

/** Source `coins/order_success.html` — the template's inline styles live
 * as classes in resources/css/app.css (.order-success-*). */
export default function OrderSuccess({ order }: Props) {
    return (
        <Layout>
            <Head title="Order Submitted — MetaIncomeHub" />
            <div className="order-success-wrap">
                <div className="order-success-card">
                    <div className="order-success-icon">
                        <i className="fas fa-check-circle" />
                    </div>
                    <h1>
                        Order <span>Submitted!</span>
                    </h1>
                    <p className="order-success-desc">
                        Your order has been received and sent to our team.
                        <br />
                        We&apos;ll process it as soon as possible.
                    </p>
                    <div className="order-success-idbox">
                        <div className="id-label">Order ID</div>
                        <div className="id-value">#{order.order_id}</div>
                    </div>
                    <Link href="/coins/" className="order-success-btn">
                        ← Back to Store
                    </Link>
                </div>
            </div>
        </Layout>
    );
}
