interface Props {
    laravelVersion: string;
}

export default function Welcome({ laravelVersion }: Props) {
    return (
        <main className="mx-auto flex min-h-screen max-w-3xl flex-col justify-center gap-2 p-8 text-zinc-700">
            <h1 className="text-2xl font-semibold text-zinc-900">DevTools Playground</h1>
            <p>Laravel for Rust {laravelVersion}</p>
        </main>
    );
}
