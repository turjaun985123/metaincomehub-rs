import Layout from '../../components/Layout';
import { EmptyNote, MethodCard, type MethodItem } from './shared';

export default function WorkMethods({ work_methods }: { work_methods: MethodItem[] }) {
    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Work <span style={{ color: 'var(--accent)' }}>Methods</span>
                </h1>
                {work_methods.length ? (
                    <div className="grid gap-4 sm:grid-cols-2">
                        {work_methods.map((m) => (
                            <MethodCard key={m.id} item={m} />
                        ))}
                    </div>
                ) : (
                    <EmptyNote text="No work methods yet." />
                )}
            </div>
        </Layout>
    );
}
