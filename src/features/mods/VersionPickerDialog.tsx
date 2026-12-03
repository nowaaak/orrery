import { useState } from "react";
import { toast } from "sonner";
import { errorMessage } from "@/api/invoke";
import { installMod } from "@/api/mods";
import type { ContentKind } from "@/bindings/ContentKind";
import type { ModVersion } from "@/bindings/ModVersion";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { useGameStore } from "@/features/launch/gameStore";
import { isContentTask } from "@/features/tasks/labels";
import { useTaskStore } from "@/features/tasks/taskStore";
import { getT, useT } from "@/i18n";
import { formatDate } from "@/lib/format";
import { useModVersions } from "./useMods";

export type VersionTarget = {
    instanceId: string;
    minecraftVersion: string;
    kind: ContentKind;
    projectId: string;
    title: string;
    currentVersionId: string | null;
};

export function VersionPickerDialog({
    target,
    open,
    onOpenChange,
}: {
    target: VersionTarget;
    open: boolean;
    onOpenChange: (open: boolean) => void;
}) {
    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent className="sm:max-w-lg">
                {open && <VersionList target={target} onDone={() => onOpenChange(false)} />}
            </DialogContent>
        </Dialog>
    );
}

function VersionList({ target, onDone }: { target: VersionTarget; onDone: () => void }) {
    const t = useT();
    const text = t.content.versions;
    const versions = useModVersions(target.instanceId, target.kind, target.projectId);
    const running = useGameStore((state) => target.instanceId in state.running);
    const contentTaskRunning = useTaskStore((state) =>
        Object.values(state.tasks).some(
            (task) =>
                isContentTask(task.kind) &&
                task.instanceId === target.instanceId &&
                task.status.type === "running",
        ),
    );
    const [pendingId, setPendingId] = useState<string | null>(null);
    const busy = running || contentTaskRunning || pendingId !== null;

    const choose = async (version: ModVersion) => {
        setPendingId(version.id);
        try {
            await installMod(
                target.instanceId,
                target.kind,
                target.projectId,
                target.title,
                version.id,
            );
            onDone();
        } catch (error) {
            toast.error(getT().content.installFailed, { description: errorMessage(error) });
            setPendingId(null);
        }
    };

    return (
        <>
            <DialogHeader>
                <DialogTitle className="text-balance">{text.title(target.title)}</DialogTitle>
                <DialogDescription>
                    {text.description(target.minecraftVersion)}
                    {target.currentVersionId && ` ${text.pinHint}`}
                </DialogDescription>
            </DialogHeader>
            {versions.error ? (
                <p className="text-sm text-destructive select-text">
                    {errorMessage(versions.error)}
                </p>
            ) : !versions.data ? (
                <div className="flex flex-col gap-2">
                    {[0, 1, 2, 3, 4].map((key) => (
                        <Skeleton key={key} className="h-11 w-full" />
                    ))}
                </div>
            ) : versions.data.length === 0 ? (
                <p className="text-sm text-muted-foreground">{text.none}</p>
            ) : (
                <ul className="-mx-1 flex max-h-[60vh] flex-col divide-y overflow-y-auto px-1">
                    {versions.data.map((version) => {
                        const current = version.id === target.currentVersionId;
                        const type = text.types[version.versionType];
                        return (
                            <li key={version.id} className="flex items-center gap-3 py-2">
                                <div className="min-w-0 flex-1">
                                    <p className="truncate text-sm font-medium">
                                        {version.versionNumber}
                                        {type && (
                                            <Badge variant="outline" className="ml-2">
                                                {type}
                                            </Badge>
                                        )}
                                    </p>
                                    <p className="truncate text-xs text-muted-foreground tabular-nums">
                                        {version.name !== version.versionNumber &&
                                            `${version.name} · `}
                                        {formatDate(version.datePublished)}
                                    </p>
                                </div>
                                {current ? (
                                    <Badge variant="secondary">{text.current}</Badge>
                                ) : (
                                    <Button
                                        size="sm"
                                        variant="outline"
                                        disabled={busy}
                                        aria-label={text.installItem(version.versionNumber)}
                                        onClick={() => void choose(version)}
                                    >
                                        {pendingId === version.id
                                            ? t.common.loading
                                            : target.currentVersionId
                                              ? text.switchTo
                                              : text.install}
                                    </Button>
                                )}
                            </li>
                        );
                    })}
                </ul>
            )}
        </>
    );
}
