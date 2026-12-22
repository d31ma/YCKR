# More ways to change a group of outgoing hosts

## A Go route may return the list and an error

A Go method marked `@ChangesOutgoingHosts("buckets")` may return `([]OutgoingHost, error)` as well as
`[]OutgoingHost`. Any other pair, such as `(string, error)`, is refused with `YC2015`. The rule of every other
language is the same as before.

```go
// @PutRoute("/list")
// @Allow(Admin)
// @ChangesOutgoingHosts("buckets")
func (controller *HostsController) PutHosts(
// @FromBody
 hosts []OutgoingHost) ([]OutgoingHost, error) {
	return hosts, nil
}
```

## A scheduled worker may change a group

The `Schedule` marker takes the optional key `changesOutgoingHosts` with the name of a group from
`outgoing.runtime`. A wrong name is refused with `YC1502`.

```go
// @Schedule({"fixedDelaySeconds":60,"changesOutgoingHosts":"buckets"})
```

## For code that uses YCKR

- YCKR checks that the return type is a list. It does not check which model the list holds: the server tool checks
  the hosts and ports of the answer when the method runs.
- YCKR does not check the return type of a scheduled worker, and it does not check that the group exists.
- `ScheduledWorker::changes_outgoing_hosts()` gives the group name, or `None`.
- `Schedule` is no longer `Copy`, because it holds the group name.
