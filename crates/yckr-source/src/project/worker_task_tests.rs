use super::task_starter::TaskStarter;

#[test]
fn a_csharp_scheduled_worker_may_return_a_task_of_the_job_input() {
    TaskStarter::CSHARP.assert_accepts_its_forms();
}

#[test]
fn an_fsharp_scheduled_worker_may_return_a_task_of_the_job_input() {
    TaskStarter::FSHARP.assert_accepts_its_forms();
}

#[test]
fn a_csharp_scheduled_worker_with_another_task_is_refused() {
    TaskStarter::CSHARP.assert_refuses_other_forms();
}

#[test]
fn an_fsharp_scheduled_worker_with_another_task_is_refused() {
    TaskStarter::FSHARP.assert_refuses_other_forms();
}
