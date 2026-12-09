import { Head, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface Props {
    session_title: string;
    username: string;
    target_date: string;
    total_rows: number;
    ok_count: number;
    duplicate_count: number;
}

/** Instagram work — submission success (source instagram_work/success.html).
 * The template's inline styles live as classes (.ig-result-*) in
 * resources/css/app.css. */
export default function InstagramSuccess({
    session_title,
    username,
    target_date,
    total_rows,
    ok_count,
    duplicate_count,
}: Props) {
    return (
        <Layout>
            <Head title="Submitted Successfully | MetaIncomeHub" />
            <div className="ig-result-wrap">
                <div className="ig-result-icon">
                    <i className="fas fa-check-circle" />
                </div>

                <h2>Submission Successful!</h2>
                <p className="ig-result-sub">
                    Your file has been submitted for <strong className="accent">{session_title}</strong>.
                </p>

                <div className="ig-result-card">
                    <div className="ig-result-rows">
                        <div className="ig-result-row">
                            <i className="fas fa-user" />
                            Username:
                            <strong>{username}</strong>
                        </div>
                        <div className="ig-result-divider" />
                        <div className="ig-result-row">
                            <i className="fas fa-calendar-day" />
                            Target Date:
                            <strong>{target_date}</strong>
                        </div>
                        <div className="ig-result-divider" />
                        <div className="ig-result-row">
                            <i className="fas fa-file-lines" />
                            Total Rows:
                            <strong>{total_rows}</strong>
                        </div>
                        <div className="ig-result-divider" />
                        <div className="ig-result-row">
                            <i className="fas fa-circle-check" />
                            Accepted:
                            <strong className="accent">{ok_count}</strong>
                        </div>
                        {duplicate_count > 0 && (
                            <>
                                <div className="ig-result-divider" />
                                <div className="ig-result-row">
                                    <i className="fas fa-triangle-exclamation danger" />
                                    Duplicates Skipped:
                                    <strong className="danger">{duplicate_count}</strong>
                                </div>
                            </>
                        )}
                    </div>
                </div>

                <Link href="/instagram-work/" className="ig-result-btn">
                    <i className="fas fa-arrow-left text-xs" />
                    Back to Sessions
                </Link>
            </div>
        </Layout>
    );
}
