# A store written by receptacle 0.5.0

`store/` is the whole `.receptacle/` directory, the empty `lock` included,
written by the published 0.5.0 binary, which records no times. It is tracked
under another name because `.gitignore` excludes `.receptacle`; the test copies
it into place. All the data is invented.

It was produced in an empty directory, with `HOME` and `XDG_CONFIG_HOME` pointed
inside a temporary one:

```sh
receptacle --version   # receptacle 0.5.0
receptacle declare '{"rec_id":"kettle","title":"Kettle","body":"Descale monthly — très important.","litres":1.7,"watts":2200,"manual":{"rec_id":"kettle-manual","title":"Manual","body":"Página 4: descaling.","pages":12}}'
receptacle declare '{"rec_id":"shelf","title":"Étagère","holds":[{"rec_id":"kettle"}],"depth_cm":30}'
cp -R .receptacle store
```

The entity file names are random, so running these again gives other names.
