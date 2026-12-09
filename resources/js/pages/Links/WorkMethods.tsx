import { Head } from '@inertiajs/react';

import Layout from '../../components/Layout';
import { EmptyNote, MethodCard, type MethodItem } from './shared';

/** Source alllinks/work_methods.html. */
export default function WorkMethods({ work_methods }: { work_methods: MethodItem[] }) {
    return (
        <Layout>
            <Head title="Work / Methods — MetaIncomeHub" />
            <div className="links-wrap">
                <div className="section" style={{ marginBottom: '2.5rem' }}>
                    <h2 className="section-title">
                        <i className="fas fa-briefcase" /> Work / Methods
                    </h2>
                    {work_methods.length ? (
                        work_methods.map((m) => <MethodCard key={m.id} item={m} />)
                    ) : (
                        <EmptyNote text="No work methods yet." />
                    )}
                </div>
            </div>
        </Layout>
    );
}
