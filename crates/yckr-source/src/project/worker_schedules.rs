use super::{CapturedFile, CapturedSources, ScheduledWorker, SnapshotContext};
use crate::interpreters::Workers;
use crate::schedule::Schedule;
use crate::worker_job_start::WorkerJobStart;
use std::collections::BTreeMap;
use std::path::Path;
use yckr_core::failure::{Failure, diagnostic, source_span};
use yckr_diagnostics::Diagnostic;

pub(super) struct WorkerSchedules;

impl WorkerSchedules {
    const WORKER_CONFIG: &'static str = ".yckrrc";
    const WORKER_ROOT: &'static str = "server/workers/";

    pub(super) fn discover(
        context: &SnapshotContext<'_>,
        captured: &CapturedSources,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<ScheduledWorker> {
        let configured = Self::configured(&captured.configs, diagnostics);
        let declared = Self::declared(&captured.server, diagnostics);
        Self::report_twice_scheduled(&configured, &declared, diagnostics);
        let mut schedules: BTreeMap<String, Schedule> = configured
            .iter()
            .map(|(relative, every_seconds)| {
                let schedule = Schedule {
                    every_seconds,
                    initial_seconds: every_seconds,
                    changes_outgoing_hosts: None,
                };
                (relative.clone(), schedule)
            })
            .collect();
        schedules.extend(declared);
        schedules
            .into_iter()
            .filter_map(|(relative, schedule)| {
                Self::worker(context, &captured.server, relative, schedule, diagnostics)
            })
            .collect()
    }

    pub(super) fn configured(
        configs: &[CapturedFile],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Workers {
        let worker_config = configs
            .iter()
            .find(|file| file.relative == Path::new(Self::WORKER_CONFIG))
            .map(|file| file.bytes.as_slice());
        Workers::from_captured(worker_config).unwrap_or_else(|failure| {
            diagnostics.extend_from_slice(failure.diagnostics());
            Workers::default()
        })
    }

    fn declared(
        server_files: &[CapturedFile],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> BTreeMap<String, Schedule> {
        server_files
            .iter()
            .filter_map(|file| Self::declared_in(file, diagnostics))
            .collect()
    }

    fn declared_in(
        file: &CapturedFile,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<(String, Schedule)> {
        let portable = file.portable();
        let worker_bytes = portable
            .starts_with(Self::WORKER_ROOT)
            .then_some(file.bytes.as_slice())?;
        let source = std::str::from_utf8(worker_bytes).ok()?;
        let schedule = Schedule::declared(&portable, source)
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()
            .flatten()?;
        Some((portable, schedule))
    }

    fn report_twice_scheduled(
        configured: &Workers,
        declared: &BTreeMap<String, Schedule>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        configured
            .iter()
            .filter(|(relative, _)| declared.contains_key(*relative))
            .for_each(|(relative, _)| diagnostics.push(Self::scheduled_twice(relative)));
    }

    fn scheduled_twice(relative: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(1502),
            format!("Worker '{relative}' declares Schedule and a .yckrrc interval; keep one"),
            Some(String::from(
                "Delete the .yckrrc entry or the Schedule marker.",
            )),
            source_span(relative, 0, relative.len()),
        )
    }

    fn worker(
        context: &SnapshotContext<'_>,
        server_files: &[CapturedFile],
        relative: String,
        schedule: Schedule,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ScheduledWorker> {
        let Some(file) = server_files
            .iter()
            .find(|file| file.relative == Path::new(&relative))
        else {
            diagnostics.push(Self::missing_worker(&relative));
            return None;
        };
        let source = context
            .discover_handler(&file.relative, file.bytes.clone())
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()?;
        let job_start = Self::job_start(&relative, &file.bytes)
            .and_then(|start| Self::one_answer(&relative, &schedule, start))
            .map_err(|failure| diagnostics.extend_from_slice(failure.diagnostics()))
            .ok()?;
        Some(ScheduledWorker {
            relative,
            every_seconds: schedule.every_seconds,
            initial_seconds: schedule.initial_seconds,
            changes_outgoing_hosts: schedule.changes_outgoing_hosts,
            job_start,
            source,
        })
    }

    fn job_start(relative: &str, bytes: &[u8]) -> Result<Option<WorkerJobStart>, Failure> {
        let source = std::str::from_utf8(bytes).unwrap_or_default();
        WorkerJobStart::declared(relative, source)
    }

    fn one_answer(
        relative: &str,
        schedule: &Schedule,
        start: Option<WorkerJobStart>,
    ) -> Result<Option<WorkerJobStart>, Failure> {
        let two_answers = [start.is_some(), schedule.changes_outgoing_hosts.is_some()];
        if two_answers == [true, true] {
            return Err(Self::answers_twice(relative));
        }
        Ok(start)
    }

    fn answers_twice(relative: &str) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(WorkerJobStart::CODE),
            format!(
                "Worker '{relative}' declares StartsJob and changesOutgoingHosts, but its POST returns one value: the job input or the list of hosts"
            ),
            Some(String::from("Split the work into two workers.")),
            source_span(relative, 0, relative.len()),
        ))
    }

    fn missing_worker(relative: &str) -> Diagnostic {
        diagnostic(
            Failure::yckr_code(2001),
            format!("Cannot inspect handler source '{relative}': source does not exist"),
            None,
            source_span(relative, 0, relative.len()),
        )
    }
}
